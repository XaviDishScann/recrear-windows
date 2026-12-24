//! Fuentes del proyecto. Nunca se consulta una ruta recibida del archivo.
//! Las carpetas que el usuario ya añadió quedan en un índice privado, ajeno
//! al proyecto. Se comprueban los bytes de cada familia usada, también en
//! Deshacer, Rehacer, el portapapeles y las referencias de exportación.
use crate::trabajo::Recursos;
use recrear_estudio::{Estudio, escena::Fuentes};
use recrear_texto::fuentes::{Catalogo, FichaLocal};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

const MAX_INDICE: usize = 32 * 1024 * 1024;
type Huella = [u8; 32];

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Referencias {
    privadas: Option<Huella>,
    usadas: BTreeMap<String, Huella>,
}

fn carpeta() -> Result<PathBuf, String> {
    if let Some(dir) = std::env::var_os("RECREAR_RECUPERACION") {
        return Ok(PathBuf::from(dir).join("Fuentes"));
    }
    #[cfg(windows)]
    let base = std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Recrear"));
    #[cfg(not(windows))]
    let base = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
        .map(|d| d.join("recrear"));
    Ok(base
        .ok_or("No se encontró la carpeta de datos de Recrear")?
        .join("Fuentes"))
}

fn ruta(id: &Huella) -> Result<PathBuf, String> {
    let nombre: String = id.iter().map(|b| format!("{b:02x}")).collect();
    Ok(carpeta()?.join(format!("{nombre}.json")))
}

fn fallo(e: std::io::Error) -> String {
    format!("No se pudo usar el índice local de fuentes. {e}")
}

fn registrar(fichas: &[FichaLocal]) -> Result<Option<Huella>, String> {
    if fichas.is_empty() {
        return Ok(None);
    }
    let bytes = serde_json::to_vec(fichas).map_err(|e| e.to_string())?;
    if bytes.len() > MAX_INDICE {
        return Err("El índice de fuentes locales es demasiado grande".into());
    }
    let id: Huella = Sha256::digest(&bytes).into();
    let p = ruta(&id)?;
    fs::create_dir_all(carpeta()?).map_err(fallo)?;
    if fs::read(&p).is_ok_and(|b| b == bytes) {
        return Ok(Some(id));
    }
    let tmp = p.with_extension(format!(
        "{}-{}.tmp",
        std::process::id(),
        super::archivo::fecha()
    ));
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(&tmp).map_err(fallo)?;
    let res = f.write_all(&bytes).and_then(|_| f.sync_all());
    drop(f);
    if let Err(e) = res.and_then(|_| fs::rename(&tmp, &p)) {
        let _ = fs::remove_file(&tmp);
        if !fs::read(&p).is_ok_and(|b| b == bytes) {
            return Err(fallo(e));
        }
    }
    Ok(Some(id))
}

fn leer_indice(id: &Huella) -> Result<Vec<FichaLocal>, String> {
    let mut bytes = Vec::new();
    fs::File::open(ruta(id)?).and_then(|f|f.take(MAX_INDICE as u64+1).read_to_end(&mut bytes))
        .map_err(|_|"Falta el índice de las fuentes privadas usadas al guardar. Abre este proyecto con el mismo perfil de usuario.")?;
    if bytes.len() > MAX_INDICE || Huella::from(Sha256::digest(&bytes)) != *id {
        return Err("El índice privado de fuentes está dañado".into());
    }
    serde_json::from_slice(&bytes).map_err(|e| format!("Índice de fuentes inválido. {e}"))
}

fn huella(f: &FichaLocal, cache: &mut HashMap<PathBuf, Huella>) -> Result<Huella, String> {
    fn archivo(p: &Path) -> std::io::Result<Huella> {
        let mut file = fs::File::open(p)?;
        let mut h = Sha256::new();
        std::io::copy(&mut file, &mut h)?;
        Ok(h.finalize().into())
    }
    let mut h = Sha256::new();
    for (peso, it, n, p) in f.archivos() {
        h.update(peso.to_le_bytes());
        h.update([it as u8]);
        h.update(n.to_le_bytes());
        let v = if let Some(&hash) = cache.get(p) {
            hash
        } else {
            let hash = archivo(p)
                .map_err(|_| format!("Ya no se encuentra el archivo local de «{}»", f.nombre))?;
            cache.insert(p.to_owned(), hash);
            hash
        };
        h.update(v);
    }
    Ok(h.finalize().into())
}

pub(super) fn guardar(e: &Estudio) -> Result<Vec<u8>, String> {
    let cat = e.cat.as_deref().map(Fuentes::cat);
    let mut usadas = BTreeMap::new();
    let mut cache = HashMap::new();
    for nombre in e.fuentes_referenciadas() {
        let f = cat
            .and_then(|c| c.familia(&nombre))
            .ok_or_else(|| format!("Falta la familia «{nombre}»"))?;
        if f.src == 'g' {
            continue;
        }
        let ficha = f
            .ficha_local()
            .ok_or_else(|| format!("No se pudo identificar la fuente local «{nombre}»"))?;
        usadas.insert(nombre, huella(&ficha, &mut cache)?);
    }
    let mut privadas = Vec::new();
    if let Some(cat) = cat {
        for f in cat
            .familias
            .iter()
            .filter(|f| f.licencia == "carpeta local")
        {
            let ficha = f
                .ficha_local()
                .ok_or_else(|| format!("No se pudo registrar la familia «{}»", f.nombre))?;
            privadas.push(ficha);
        }
    }
    let refs = Referencias {
        privadas: registrar(&privadas)?,
        usadas,
    };
    serde_json::to_vec(&refs).map_err(|e| e.to_string())
}

pub(super) fn abrir(datos: &[u8], rs: Arc<Recursos>) -> Result<Arc<dyn Fuentes>, String> {
    if datos.len() > MAX_INDICE {
        return Err("Demasiadas referencias de fuentes".into());
    }
    let refs: Referencias = serde_json::from_slice(datos)
        .map_err(|e| format!("Referencias de fuentes inválidas. {e}"))?;
    let mut familias = rs.cat.familias.clone();
    if let Some(id) = refs.privadas {
        let mut locales = Vec::new();
        for ficha in leer_indice(&id)? {
            locales.push(Arc::new(ficha.abrir_privada()?));
        }
        // Un nombre que ahora coincida con el de una nueva fuente instalada
        // sigue designando la familia de carpeta elegida al guardar.
        let nombres: std::collections::HashSet<_> = locales.iter().map(|f| &f.nombre).collect();
        familias.retain(|f| !nombres.contains(&f.nombre));
        familias.extend(locales);
    }
    let cat = Catalogo { familias };
    let mut cache = HashMap::new();
    for (nombre, esperada) in refs.usadas {
        let f = cat
            .familia(&nombre)
            .and_then(|f| f.ficha_local())
            .ok_or_else(|| format!("Falta la fuente local «{nombre}» del proyecto"))?;
        if huella(&f, &mut cache)? != esperada {
            return Err(format!(
                "La versión instalada de «{nombre}» difiere de la que usaste al guardar"
            ));
        }
    }
    if refs.privadas.is_some() {
        Ok(Arc::new(cat))
    } else {
        Ok(rs)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::trabajo::{self, Escena, Modo, Motor};
    use recrear_estudio::{Estilo, Ref};
    use recrear_texto::editable::EscenaDoc;

    // Usa el PNG real de comprobación, el catálogo del equipo, los archivos
    // variables distribuidos y el mismo renderizador de Estudio que el usuario.
    #[test]
    #[ignore = "requiere RECREAR_FUENTES, RECREAR_TESSDATA, RECREAR_RECUPERACION y fuentes del sistema"]
    fn proyecto_con_fuentes_instaladas_y_de_carpeta() -> Result<(), String> {
        assert!(std::env::var_os("RECREAR_RECUPERACION").is_some());
        let base = Path::new(env!("CARGO_MANIFEST_DIR"));
        let d = trabajo::abrir(&base.join("comprobar/texto.png"))?;
        let rec = trabajo::recrear(&d, Motor::Fiel, Modo::Exacta)?;
        let Some(Escena::Fiel(fiel)) = &rec.escena else {
            return Err("Faltan trazados".into());
        };
        let mut sc = EscenaDoc::de(fiel);
        sc.poner_exacta(rec.exacta.as_ref().ok_or("Falta corrección")?);
        let (w, h) = (d.im.w, d.im.h);
        let orig = Arc::new(d.im.rgba);
        let rs = trabajo::recursos_texto()?;
        let mut cat = Catalogo {
            familias: rs.cat.familias.clone(),
        };
        let instalada = cat
            .familias
            .iter()
            .filter(|f| f.instalada())
            .find(|f| f.nombre_original() == "Arial")
            .or_else(|| {
                cat.familias
                    .iter()
                    .find(|f| f.instalada() && f.cara(400).is_some())
            })
            .ok_or("Falta fuente instalada")?
            .nombre
            .clone();
        let nuevas = Catalogo::de_carpeta_privada(base.join("variables"));
        assert!(cat.agregar_locales(nuevas) > 0);
        let privada = cat
            .familias
            .iter()
            .find(|f| f.licencia == "carpeta local" && f.nombre_original() == "Inter")
            .ok_or("Falta Inter de carpeta")?
            .nombre
            .clone();
        let mut e = Estudio::nuevo(sc, orig.clone(), Some(Arc::new(cat)));
        e.sel = vec![Ref::P(0)];
        e.flecha(0.7340873847364829, -1.7543829896325, false, 1.);
        e.confirmar();
        e.repintar_todo();
        let confirmada = e.lienzo.px.clone();
        let i = e
            .texto_nuevo(27.5, 31.125)
            .ok_or("No se pudo añadir texto")?;
        e.escribir("Cambio de familia, ñ y ç");
        e.terminar_texto();
        e.sel = vec![Ref::C(i)];
        let estilo = |nombre: &str| Estilo {
            font: Some(nombre.into()),
            peso: Some(405.17),
            tracking: Some(-0.183),
            ..Default::default()
        };
        e.estilo(&estilo(&instalada));
        e.copiar();
        e.repintar_todo();
        let anterior = e.lienzo.px.clone();
        e.estilo(&estilo(&privada));
        e.repintar_todo();
        let siguiente = e.lienzo.px.clone();
        assert!(anterior != siguiente && anterior != confirmada);
        assert!(e.deshacer());
        e.sel = vec![Ref::P(0), Ref::C(i)];
        e.repintar_todo();
        assert!(e.lienzo.px == anterior);
        let estado = e.guardar_estado()?;
        let token = guardar(&e)?;
        assert!(!String::from_utf8_lossy(&token).contains("variables"));
        let (hist, fut) = (e.hist.len(), e.fut.len());
        let tr = e.tr.clone();
        drop(e);
        drop(rs);
        let rs = Arc::new(trabajo::recursos_texto()?);
        let fuentes = abrir(&token, rs.clone())?;
        assert!(!fuentes.cat().familia(&privada).unwrap().incrustable);
        let abrir =
            |datos: &[u8]| Estudio::abrir_estado(datos, orig.clone(), Some(fuentes.clone()), w, h);
        let mut e = abrir(&estado)?;
        assert_eq!((hist, fut), (e.hist.len(), e.fut.len()));
        assert_eq!(tr, e.tr);
        assert_eq!(e.sel, [Ref::P(0), Ref::C(i)]);
        assert_eq!(e.copiado[0].1.as_ref().unwrap().font, instalada);
        assert!(e.lienzo.px == anterior);
        assert!(e.rehacer());
        e.repintar_todo();
        assert!(e.lienzo.px == siguiente);
        assert_eq!(e.sc.cajas[i].peso_fino, Some(40517));
        e.editar_texto(i, Some(2));
        e.escribir("É");
        e.repintar_todo();
        let borrador = e.guardar_estado()?;
        let mut ab = abrir(&borrador)?;
        assert!(e.lienzo.px == ab.lienzo.px);
        assert_eq!(ab.tx.as_ref().unwrap().cursor, 3);
        ab.escribir("∞");
        e.escribir("∞");
        assert_eq!(ab.sc.cajas[i].plain(), e.sc.cajas[i].plain());
        ab.cancelar();
        ab.repintar_todo();
        assert!(ab.lienzo.px == confirmada);
        let mut dañado: serde_json::Value = serde_json::from_slice(&borrador).unwrap();
        dañado["tx"]["cursor"] = serde_json::json!(999999);
        assert!(abrir(&serde_json::to_vec(&dañado).unwrap()).is_err());
        let mut falsa: Referencias = serde_json::from_slice(&token).unwrap();
        falsa.usadas.get_mut(&instalada).unwrap()[0] ^= 1;
        assert!(super::abrir(&serde_json::to_vec(&falsa).unwrap(), rs).is_err());
        assert!(Estudio::abrir_estado(&estado, orig.clone(), None, w, h).is_err());
        eprintln!(
            "{}×{} · {} piezas · fuentes «{}» y «{}» · {} deshacer y {} rehacer · 0 píxeles distintos",
            w,
            h,
            e.sc.piezas.len(),
            instalada,
            privada,
            hist,
            fut
        );
        Ok(())
    }
}
