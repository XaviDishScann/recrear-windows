//! Repite la búsqueda con la familia correcta ausente antes de iniciar el ajuste.
use recrear_texto::{contraste::analizar, fuentes::Catalogo, lienzo::Img};
use serde_json::{Value, json};
use std::{collections::HashSet, env, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut argumentos = env::args_os().skip(1);
    let raiz =
        PathBuf::from(argumentos.next().ok_or("Falta la carpeta de imágenes")?).canonicalize()?;
    let salida = PathBuf::from(argumentos.next().ok_or("Falta el destino JSON")?);
    let carpetas: Vec<_> = argumentos.map(PathBuf::from).collect();
    let todas = Catalogo::de_carpetas(&carpetas);
    let casos: Vec<Value> = serde_json::from_slice(&fs::read(raiz.join("muestra.json"))?)?;
    assert!(!casos.is_empty() && todas.len() > 1);
    let mut usados = HashSet::new();
    let mut resultados = vec![];
    for original in casos {
        let nombre = original["familia"].as_str().ok_or("Falta la familia")?;
        let archivo = original["archivo"].as_str().ok_or("Falta el archivo")?;
        let ruta = raiz.join(archivo).canonicalize()?;
        assert!(ruta.starts_with(&raiz) && usados.insert(ruta.clone()));
        let ausente = nombre.to_lowercase();
        let cat = Catalogo {
            familias: todas
                .iter()
                .filter(|f| f.nombre.to_lowercase() != ausente)
                .cloned()
                .collect(),
        };
        assert_eq!(
            cat.familias.len() + 1,
            todas.len(),
            "Se esperaba una entrada por familia en {archivo}"
        );
        let im = recrear_nucleo::entrada::abrir_archivo(&ruta).map_err(|_| "Imagen ilegible")?;
        let consulta = analizar(
            &cat,
            &Img {
                w: im.w,
                h: im.h,
                rgba: im.rgba,
            },
            original["texto"].as_str().ok_or("Falta la transcripción")?,
        );
        let candidatas = consulta.as_deref().unwrap_or_default();
        assert!(
            candidatas
                .iter()
                .all(|c| c.familia.to_lowercase() != ausente)
        );
        assert!(candidatas.windows(2).all(|c| c[0].error <= c[1].error));
        let filas: Vec<_> = candidatas
            .iter()
            .map(|c| json!([c.familia, c.peso, c.cursiva, c.error, c.medida.is_some()]))
            .collect();
        resultados.push(
            json!({"archivo":archivo,"retirada":nombre,"aviso":consulta.err(),"finalistas":filas}),
        );
    }
    let informe = json!({"catalogo":todas.iter().map(|f|&f.nombre).collect::<Vec<_>>(),
        "columnas":["familia","peso","cursiva","error","medida"],"casos":resultados});
    serde_json::to_writer(fs::File::create_new(salida)?, &informe)?;
    Ok(())
}
