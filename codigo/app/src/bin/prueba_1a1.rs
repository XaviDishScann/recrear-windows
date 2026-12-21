//! Prueba de Recrear 1:1. La referencia es el RGBA abierto por la app (ya compuesto sobre blanco).
//! Se mide el lienzo y el SVG exportado, leído por resvg. Con el motor fiel también se pinta la escena
//! simulando las coordenadas SVG de la app (dos decimales). Los demás no tienen ese tercer pintado.
//! Uso: prueba_1a1 LISTA.txt SALIDA.tsv [modo: exacta|afinada] [motor: fiel|anterior]
use recrear_app::trabajo::{self, Modo, Motor};
use std::io::Write;

fn distintos(a: &[u8], b: &[u8], w: usize, h: usize) -> Result<usize, String> {
    let n = w.checked_mul(h).and_then(|n| n.checked_mul(4));
    if n == Some(0) || n != Some(a.len()) || n != Some(b.len()) {
        return Err(format!("RGBA de {w}×{h} con {} y {} bytes", a.len(), b.len()));
    }
    Ok(a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(p, q)| p != q).count())
}

fn medir(d: &trabajo::Documento, r: &trabajo::Recreacion) -> Result<String, String> {
    let (w, h, original) = (d.im.w, d.im.h, &d.im.rgba);
    let lienzo = distintos(&r.pintado, original, w, h)?;
    let svg_app = match &r.exacta {
        Some(sc) => {
            let px = recrear_nucleo::precision::pintar(sc, true);
            distintos(&px, original, w, h)?.to_string()
        }
        None => "-".to_owned(),
    };
    let px = trabajo::pintar_con_resvg(&r.svg, w as u32, h as u32)?;
    let rv = distintos(&px, original, w, h)?;
    Ok(format!(
        "{w}\t{h}\t{:?}\t{}\t{}\t{lienzo}\t{svg_app}\t{rv}\t{}\t{}\t{}",
        r.motor,
        r.nota_formas,
        r.corregidos,
        r.ms,
        r.svg.len(),
        r.aviso.as_deref().unwrap_or_default()
    ))
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let modo = match a.get(3).map(String::as_str) {
        None | Some("exacta") => Modo::Exacta,
        Some("afinada") => Modo::Afinada,
        _ => panic!("modo desconocido"),
    };
    let motor = match a.get(4).map(String::as_str) {
        None | Some("fiel") => Motor::Fiel,
        Some("anterior") => Motor::Anterior,
        _ => panic!("motor desconocido"),
    };
    let mut out = std::fs::File::create(&a[2]).unwrap();
    writeln!(
        out,
        "archivo\tw\th\tmotor\tnota_formas\tcorregidos\tlienzo\tsvg_app\tresvg\tms\tsvg_bytes\taviso"
    )
    .unwrap();
    for ruta in std::fs::read_to_string(&a[1])
        .unwrap()
        .lines()
        .filter(|l| !l.is_empty())
    {
        let p = std::path::Path::new(ruta);
        let nombre = p.file_name().unwrap().to_string_lossy();
        let linea = match trabajo::abrir(p) {
            Err(e) => format!("-\t-\tno_abre\t-\t-\t-\t-\t-\t-\t-\t{e}"),
            Ok(d) => trabajo::recrear(&d, motor, modo)
                .and_then(|r| medir(&d, &r))
                .unwrap_or_else(|e| format!("{}\t{}\terror\t-\t-\t-\t-\t-\t-\t-\t{e}", d.im.w, d.im.h)),
        };
        writeln!(out, "{nombre}\t{linea}").unwrap();
        out.flush().unwrap();
        eprintln!("{nombre}");
    }
}

#[cfg(test)]
mod tests {
    use super::distintos;

    #[test]
    fn cuenta_pixeles_rgba_incluido_el_alfa() {
        let original = [10, 20, 30, 255, 100, 120, 140, 255];
        let mut copia = original;
        assert_eq!(distintos(&original, &copia, 2, 1), Ok(0));
        copia[3] = 254;
        assert_eq!(distintos(&original, &copia, 2, 1), Ok(1));
        copia[4..].fill(0);
        assert_eq!(distintos(&original, &copia, 2, 1), Ok(2));
    }

    #[test]
    fn no_acepta_prefijos_iguales_ni_imagenes_vacias() {
        assert!(distintos(&[0; 4], &[0; 8], 2, 1).is_err());
        assert!(distintos(&[0; 8], &[0; 4], 1, 1).is_err());
        assert!(distintos(&[0; 7], &[0; 7], 2, 1).is_err());
        assert!(distintos(&[], &[], 0, 0).is_err());
        assert!(distintos(&[], &[], usize::MAX, 4).is_err());
    }
}
