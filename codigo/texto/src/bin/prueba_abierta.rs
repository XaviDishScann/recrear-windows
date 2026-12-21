//! Identificación abierta con recortes locales y transcripción conocida.
//! Protocolo en pruebas/benchmarks-texto/abierto. No escribe fuentes ni recortes.
use recrear_texto::{
    afinar,
    fuentes::Catalogo,
    lienzo::Img,
    ocr::{self, Prop},
    tipografia::Fam,
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
};

// Umbral de laboratorio, fijado antes de medir. No modifica la decisión de la app.
const UMBRAL: f64 = 0.04;

fn clave(s: &str) -> String {
    s.trim().to_lowercase()
}

struct Prediccion {
    nombres: Vec<String>,
    peso: u16,
    cursiva: bool,
    error: Option<f64>,
}

impl Prediccion {
    fn acepta(&self) -> bool {
        self.error.is_some_and(|v| v <= UMBRAL)
    }
}

// El ganador lo decide el programa. Las demás sugerencias vienen de la
// preselección de ocr::fit, que puede devolver menos de cinco familias.
fn predecir(src: &Img, texto: &str, posibles: &[Fam]) -> Option<Prediccion> {
    if posibles.is_empty() {
        return None;
    }
    let (w, h) = (src.w as f64, src.h as f64);
    let p = Prop {
        cx: w / 2.0,
        cy: h / 2.0,
        w,
        h,
        text: texto.into(),
        ..Default::default()
    };
    let opciones = ocr::OpcFit {
        verify: Some(false),
        ..Default::default()
    };
    let f = ocr::fit(src, &p, texto, &opciones, posibles)?;
    let (familia, peso, cursiva, error) = match afinar::elegir_en(src, &f, posibles, Some([p.cx, p.cy, w, h, 0.0])) {
        Some((fm, wt, it, r)) => (clave(&fm.nombre), wt, it, Some(r.rel)),
        None => (clave(f.nombre()), f.wt, f.it, None),
    };
    let mut nombres = vec![familia];
    for (nombre, _, _) in f.cand {
        let n = clave(&nombre);
        if !nombres.contains(&n) {
            nombres.push(n);
        }
        if nombres.len() == 5 {
            break;
        }
    }
    Some(Prediccion {
        nombres,
        peso,
        cursiva,
        error: error.filter(|v| v.is_finite()),
    })
}

#[derive(Default)]
struct Eventos {
    disponible: bool,
    rango: Option<usize>,
    estilo: bool,
    positivo: bool,
    negativo: bool,
    sugiere_sin: bool,
    alternativas: usize,
}

fn eventos(
    verdad: &str,
    peso: u16,
    cursiva: bool,
    con: Option<&Prediccion>,
    sin: Option<&Prediccion>,
    disponible: bool,
    alternativas: usize,
) -> Eventos {
    let rango = con
        .and_then(|r| r.nombres.iter().position(|n| n == verdad))
        .map(|i| i + 1);
    Eventos {
        disponible,
        rango,
        estilo: rango == Some(1) && con.is_some_and(|p| p.peso == peso && p.cursiva == cursiva),
        positivo: con.is_some_and(Prediccion::acepta),
        negativo: sin.is_some_and(Prediccion::acepta),
        sugiere_sin: sin.is_some(),
        alternativas,
    }
}

fn resumen(filas: &[&Eventos]) -> Value {
    let cuenta = |f: fn(&Eventos) -> bool| filas.iter().filter(|x| f(x)).count();
    json!({
        "con_fuente":{
            "n": cuenta(|e|e.disponible),
            "familia_top1":cuenta(|e|e.rango==Some(1)),
            "familia_top5":cuenta(|e|e.rango.is_some()),
            "familia_peso_cursiva_top1":cuenta(|e| e.estilo),
            "aceptadas":cuenta(|e|e.positivo),
            "aceptadas_correctas":cuenta(|e|e.positivo && e.rango==Some(1)),
        },
        "sin_fuente":{
            "n":filas.len(),
            "n_con_alternativas":cuenta(|e|e.alternativas>0),
            "sugerencias":cuenta(|e|e.sugiere_sin),
            "falsos_positivos":cuenta(|e|e.negativo),
            "rechazos":cuenta(|e|!e.negativo)
        }
    })
}

fn ejecutar(dir: &Path, salida: &Path, fams: &[Fam]) -> Result<(), Box<dyn std::error::Error>> {
    let dir = dir.canonicalize()?;
    let datos: Vec<Value> = serde_json::from_slice(&fs::read(dir.join("muestra.json"))?)?;
    if datos.is_empty() || fams.is_empty() {
        return Err("La muestra y las candidatas deben contener datos".into());
    }
    let mut grupos = BTreeMap::<String, Vec<usize>>::new();
    let mut observaciones = vec![];
    let mut resultados = vec![];
    let mut rutas = HashSet::new();
    for (i, caso) in datos.iter().enumerate() {
        let campo = |k: &str| {
            caso[k]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .ok_or("Campo de texto vacío o ausente")
        };
        let (archivo, texto, familia, escritura) = (
            campo("archivo")?,
            campo("texto")?,
            clave(campo("familia")?),
            campo("escritura")?,
        );
        if escritura.len() != 4 || !escritura.bytes().all(|b| b.is_ascii_alphabetic()) || texto.chars().count() > 300 {
            return Err("Escritura o texto inválidos".into());
        }
        let peso = caso["peso"]
            .as_u64()
            .filter(|v| (1..=1000).contains(v))
            .ok_or("Peso inválido")? as u16;
        let cursiva = caso["cursiva"].as_bool().ok_or("Falta el indicador de cursiva")?;
        let ruta = dir.join(archivo).canonicalize()?;
        if !ruta.starts_with(&dir) || !rutas.insert(ruta.clone()) {
            return Err("Recorte repetido o fuera del directorio".into());
        }
        let im = recrear_nucleo::entrada::abrir_archivo(&ruta).map_err(|_| "Recorte ilegible")?;
        if im.w > 4096 || im.h > 1024 {
            return Err("Usa recortes de una sola línea de hasta 4096 × 1024".into());
        }
        let src = Img {
            w: im.w,
            h: im.h,
            rgba: im.rgba,
        };
        // Preselección independiente de la etiqueta. Exige las letras de la muestra,
        // evitando que una fila de glifos de sustitución cuente como alternativa.
        let cubre = |f: &Fam, w: u16, it: bool| {
            f.f.cara_estilo(w, it)
                .is_some_and(|c| texto.chars().all(|ch| ch.is_whitespace() || c.tiene(ch as u32)))
        };
        let con: Vec<Fam> = fams
            .iter()
            .filter(|f| {
                f.f.pesos.iter().any(|&w| cubre(f, w, false)) || f.f.pesos_it.iter().any(|&w| cubre(f, w, true))
            })
            .cloned()
            .collect();
        let disponible = con
            .iter()
            .any(|f| clave(&f.f.nombre) == familia && cubre(f, peso, cursiva));
        let sin: Vec<Fam> = con.iter().filter(|f| clave(&f.f.nombre) != familia).cloned().collect();
        let alternas = sin.iter().map(|f| clave(&f.f.nombre)).collect::<HashSet<_>>().len();
        // Se vuelve a ejecutar toda la búsqueda tras excluir todos los cortes de
        // la familia. No se reutiliza el ganador ni su geometría en la segunda pasada.
        let a = if disponible { predecir(&src, texto, &con) } else { None };
        let b = predecir(&src, texto, &sin);
        if b.as_ref().is_some_and(|p| p.nombres.contains(&familia)) {
            return Err("Fuga de la etiqueta en la búsqueda negativa".into());
        }
        let e = eventos(&familia, peso, cursiva, a.as_ref(), b.as_ref(), disponible, alternas);
        let estilo = format!("{}-{}", peso, if cursiva { "cursiva" } else { "recta" });
        for g in [
            "total".to_string(),
            format!("estilo/{estilo}"),
            format!("escritura/{escritura}"),
        ] {
            grupos.entry(g).or_default().push(i);
        }
        observaciones.push(
            json!({"i":i,"escritura":escritura,"estilo":estilo,"disponible":disponible,
            "rango_familia":e.rango,"estilo_exacto":e.estilo,"alternativas":alternas,
            "error_con":a.as_ref().and_then(|p|p.error),"error_sin":b.as_ref().and_then(|p|p.error),
            "sugiere_sin":e.sugiere_sin,"acepta_con":e.positivo,"acepta_sin":e.negativo}),
        );
        resultados.push(e);
        eprintln!("{}/{} · {escritura}", i + 1, datos.len());
    }
    let informes: BTreeMap<_, _> = grupos
        .into_iter()
        .map(|(grupo, ids)| (grupo, resumen(&ids.iter().map(|&i| &resultados[i]).collect::<Vec<_>>())))
        .collect();
    let n = fams.iter().map(|f| clave(&f.f.nombre)).collect::<HashSet<_>>().len();
    let informe = json!({"protocolo":1,"umbral_rel":UMBRAL,"familias":n,"grupos":informes,"casos":observaciones});
    let mut f = fs::File::create_new(salida)?;
    serde_json::to_writer_pretty(&mut f, &informe)?;
    writeln!(f)?;
    println!("{}", informe["grupos"]["total"]);
    Ok(())
}

// Solo intervienen las formas de las candidatas. El modo de sondeo no
// recibe ni carga un manifiesto de imágenes, textos o etiquetas reales.
fn sondear(cat: &Catalogo, salida: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let mut caras = vec![];
    for f in &cat.familias {
        for (pesos, it) in [(&f.pesos, false), (&f.pesos_it, true)] {
            for &wt in pesos {
                if let Some(c) = f.cara_estilo(wt, it) {
                    caras.push(c);
                    if caras.len() > 40 {
                        return Err("Selecciona un grupo de hasta 40 caras para el sondeo".into());
                    }
                }
            }
        }
    }
    if caras.len() < 2 {
        return Err("Se necesitan dos o más caras para el sondeo".into());
    }
    let inicio = std::time::Instant::now();
    let s = recrear_texto::fuentes::desempate::sugerir(&caras, 6);
    eprintln!("Sondeo en {:.1} ms", inicio.elapsed().as_secs_f64() * 1000.0);
    let informe = json!({
        "caras": caras.len(), "pares":s.pares, "separados":s.separados,
        "ensayados":s.ensayados, "texto":s.texto
    });
    let mut f = fs::File::create_new(salida)?;
    serde_json::to_writer_pretty(&mut f, &informe)?;
    writeln!(f)?;
    println!("{informe}");
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let dir = PathBuf::from(
        args.next()
            .ok_or("Uso: prueba_abierta MUESTRA|--sondar SALIDA.json [--sistema] [--carpeta DIR] [--catalogo DIR]")?,
    );
    let salida = PathBuf::from(args.next().ok_or("Falta la ruta de salida")?);
    if salida.exists() {
        return Err("El informe de destino ya existe".into());
    }
    let mut familias = vec![];
    let mut carpetas = vec![];
    while let Some(arg) = args.next() {
        if arg == "--sistema" {
            carpetas.extend(recrear_texto::fuentes::carpetas_sistema());
        } else if arg == "--carpeta" || arg == "--catalogo" {
            let ruta = PathBuf::from(args.next().ok_or("Falta un directorio")?);
            if !ruta.is_dir() {
                return Err("Directorio de fuentes inexistente".into());
            }
            if arg == "--carpeta" {
                carpetas.push(ruta);
            } else {
                let cat = Catalogo::cargar(&ruta);
                if cat.familias.is_empty() {
                    return Err("Catálogo vacío".into());
                }
                familias.extend(cat.familias);
            }
        } else {
            return Err("Opción no reconocida".into());
        }
    }
    familias.extend(Catalogo::de_carpetas(&carpetas));
    if dir == Path::new("--sondar") {
        return sondear(&Catalogo { familias }, &salida);
    }
    ejecutar(&dir, &salida, &ocr::fams_de(&familias))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn pred(nombres: &[&str], error: f64) -> Prediccion {
        Prediccion {
            nombres: nombres.iter().map(|s| s.to_string()).collect(),
            peso: 400,
            cursiva: false,
            error: Some(error),
        }
    }
    #[test]
    fn separa_sugerencia_falso_positivo_y_abstencion() {
        let a = pred(&["otra", "real"], 0.06);
        let b = pred(&["otra"], 0.01);
        let x = eventos("real", 400, false, Some(&a), Some(&b), true, 1);
        let y = eventos("real", 400, true, Some(&b), Some(&a), true, 1);
        let z = eventos("real", 400, true, None, None, false, 0);
        let r = resumen(&[&x, &y, &z]);
        assert_eq!(r["con_fuente"]["n"], 2);
        assert_eq!(r["con_fuente"]["familia_top1"], 0);
        assert_eq!(r["con_fuente"]["familia_top5"], 1);
        assert_eq!(r["sin_fuente"]["sugerencias"], 2);
        assert_eq!(r["sin_fuente"]["n"], 3);
        assert_eq!(r["sin_fuente"]["falsos_positivos"], 1);
    }
    #[test]
    fn un_peso_distinto_no_cuenta_como_estilo_exacto() {
        let a = pred(&["real"], 0.04);
        let x = eventos("real", 700, false, Some(&a), None, true, 0);
        assert!(x.positivo);
        assert!(!x.estilo);
        assert_eq!(x.rango, Some(1));
    }
}
