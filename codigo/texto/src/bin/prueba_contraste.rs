//! Prueba el mismo método que el panel local del Estudio. Cada par contiene
//! dos líneas de la misma cara y dos transcripciones, sin dar su nombre al motor.
use recrear_texto::{
    contraste::{Ajuste, analizar, combinar},
    fuentes::Catalogo,
    lienzo::Img,
};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};
type Resultado<T> = Result<T, Box<dyn std::error::Error>>;

fn leer(dir: &Path, v: &Value, usados: &mut HashSet<PathBuf>) -> Resultado<Img> {
    let p = dir
        .join(v["archivo"].as_str().ok_or("Falta archivo")?)
        .canonicalize()?;
    if !p.starts_with(dir) || !usados.insert(p.clone()) {
        return Err("Archivo repetido o fuera del directorio".into());
    }
    let im = recrear_nucleo::entrada::abrir_archivo(&p).map_err(|_| "Imagen ilegible")?;
    Ok(Img {
        w: im.w,
        h: im.h,
        rgba: im.rgba,
    })
}

fn main() -> Resultado<()> {
    let mut args = std::env::args_os().skip(1);
    let mut carpeta = || -> Resultado<PathBuf> {
        Ok(PathBuf::from(
            args.next()
                .ok_or("Se necesitan dos carpetas de muestras y un informe")?,
        )
        .canonicalize()?)
    };
    let a = carpeta()?;
    let b = carpeta()?;
    let informe = PathBuf::from(args.next().ok_or("Falta la ruta de salida")?);
    let mut familias = vec![];
    let mut rutas = vec![];
    while let Some(op) = args.next() {
        if op == "--sistema" {
            rutas.extend(recrear_texto::fuentes::carpetas_sistema());
            continue;
        }
        let p = PathBuf::from(args.next().ok_or("Falta directorio de fuentes")?).canonicalize()?;
        if op == "--catalogo" {
            familias.extend(Catalogo::cargar(&p).familias)
        } else if op == "--carpeta" {
            rutas.push(p)
        } else {
            return Err("Opción inválida".into());
        }
    }
    familias.extend(Catalogo::de_carpetas(&rutas));
    if familias.is_empty() {
        return Err("Catálogo vacío".into());
    }
    let cat = Catalogo { familias };
    let datos = |dir: &Path| -> Resultado<Vec<Value>> {
        Ok(serde_json::from_slice(&fs::read(
            dir.join("muestra.json"),
        )?)?)
    };
    let (pa, pb) = (datos(&a)?, datos(&b)?);
    if pa.is_empty() || pa.len() != pb.len() {
        return Err("Se necesitan dos series completas".into());
    }
    let mut usados = HashSet::new();
    let mut detalles = vec![];
    let mut aciertos = [0; 3];
    let mut estilos = [0; 3];
    let mut empates = [0; 3];
    let mut vacios = [0; 3];
    for (i, (x, y)) in pa.iter().zip(&pb).enumerate() {
        if ["familia", "peso", "cursiva", "escritura"]
            .iter()
            .any(|k| x[*k] != y[*k])
        {
            return Err(format!("Pares desalineados en {i}").into());
        }
        let verdad = x["familia"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .ok_or("Familia desconocida")?
            .to_lowercase();
        let peso = x["peso"].as_u64().ok_or("Falta peso")?;
        let it = x["cursiva"].as_bool().ok_or("Falta estilo")?;
        let ia = leer(&a, x, &mut usados)?;
        let ib = leer(&b, y, &mut usados)?;
        if ia.w == ib.w && ia.h == ib.h && ia.rgba == ib.rgba {
            return Err("Muestras A y B idénticas".into());
        }
        let mut motivos = vec![];
        let mut medir = |img: &Img, v: &Value| -> Resultado<Vec<Ajuste>> {
            Ok(analizar(
                &cat,
                img,
                v["texto"].as_str().ok_or("Transcripción ausente")?,
            )
            .unwrap_or_else(|e| {
                motivos.push(e);
                vec![]
            }))
        };
        let ma = medir(&ia, x)?;
        let mb = medir(&ib, y)?;
        let mut pista = vec![];
        for (k, lista) in [
            combinar(std::slice::from_ref(&ma)),
            combinar(std::slice::from_ref(&mb)),
            combinar(&[ma, mb]),
        ]
        .into_iter()
        .enumerate()
        {
            let Some(f) = lista.first() else {
                vacios[k] += 1;
                pista.push(Value::Null);
                continue;
            };
            let empate = lista
                .get(1)
                .is_some_and(|s| (s.error - f.error).abs() < 0.00001);
            let correcta = !empate && f.familia.to_lowercase() == verdad;
            let exacta = correcta && f.peso as u64 == peso && f.cursiva == it;
            aciertos[k] += correcta as usize;
            estilos[k] += exacta as usize;
            empates[k] += empate as usize;
            pista.push(json!({"primera":f.familia,"peso":f.peso,"cursiva":f.cursiva,"error":f.error,"empate":empate,
            "segunda":lista.get(1).map(|s|(&s.familia,s.error)),"familia_exacta":correcta,"estilo_exacto":exacta}));
        }
        detalles.push(json!({"indice":i,"escritura":x["escritura"],"esperada":verdad,"peso":peso,"cursiva":it,"medidas":pista,"avisos":motivos}));
    }
    let resumen = json!({"orden":["A","B","A+B"],"casos":pa.len(),"catalogo":cat.familias.len(),"familia":aciertos,"estilo":estilos,"empates":empates,"sin_finalistas":vacios});
    println!("{resumen}");
    serde_json::to_writer_pretty(
        fs::File::create_new(informe)?,
        &json!({"resumen":resumen,"detalles":detalles}),
    )?;
    Ok(())
}
