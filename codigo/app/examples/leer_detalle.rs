//! OCR de una página con el lector del escritorio. Devuelve los renglones completos.
use recrear_app::trabajo;
use recrear_texto::tess::Lector;
use std::path::Path;
fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().collect();
    if args.len() != 5 {
        return Err("leer_detalle PDF indice tessdata idioma".into());
    }
    let p = Path::new(&args[1]);
    let d = trabajo::abrir_nivel(p, args[2].parse().map_err(|_| "Página inválida")?, 1)?;
    let mut lector = Lector::nuevo(&args[3], &args[4])?;
    let mut lineas = Vec::new();
    for bloque in lector.leer(&d.im.rgba, d.im.w, d.im.h, 3) {
        for parrafo in bloque.paragraphs {
            for l in parrafo.lines {
                let s = l
                    .words
                    .into_iter()
                    .map(|w| w.text)
                    .collect::<Vec<_>>()
                    .join(" ");
                if !s.trim().is_empty() {
                    lineas.push(s);
                }
            }
        }
    }
    println!(
        "{}",
        serde_json::json!({"texto":lineas.join("\n"),"metodo":"OCR por renglones","pagina":d.pagina+1,"paginas":d.paginas,"dpi":d.dpi})
    );
    Ok(())
}
