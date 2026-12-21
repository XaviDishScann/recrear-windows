//! El oráculo solo se usa al comparar la salida. Se sustituyen todos los píxeles
//! del rectángulo antes de construir la escena, con dos oclusiones diferentes.
#[path = "comun/zonas.rs"]
mod zonas;

const W: usize = 96;
const H: usize = 86;
const Z: [usize; 4] = [25, 24, 71, 62];

fn modelo(n: usize, x: usize, y: usize) -> [u8; 3] {
    let (x, y) = (x as u8, y as u8);
    let (base, tinta) = ([243, 244, 247], [17, 38, 59]);
    match n {
        0 => base,
        1 => [x, 250 - x * 2, 39 + x],
        2 => [y + 10, y / 3, 205 - y],
        3 => {
            if y == 37 || (48..=50).contains(&y) {
                tinta
            } else {
                base
            }
        }
        4 => {
            if x == 34 || x == 64 {
                tinta
            } else {
                base
            }
        }
        5 => {
            if (x / 4 + y / 3) % 2 == 1 {
                base
            } else {
                tinta
            }
        }
        6 => {
            if (x as u16 + y as u16 * 2) % 7 < 2 {
                [85, 104, 140]
            } else {
                base
            }
        }
        7 => {
            if x % 6 == 0 || y % 8 == 0 {
                tinta
            } else {
                base
            }
        }
        8 => {
            if x == 34 || x == 64 || y == 37 || (48..=50).contains(&y) {
                tinta
            } else {
                base
            }
        }
        _ => unreachable!(),
    }
}

#[test]
fn reconstruccion_de_fondos_con_verdad_oculta() {
    evaluar(
        0,
        &[
            "plano",
            "gradiente X",
            "gradiente Y",
            "filas",
            "columnas",
            "damero",
            "diagonal",
            "rejilla",
        ],
    );
}

#[test]
fn tabla_irregular_con_verdad_oculta() {
    evaluar(8, &["tabla irregular"]);
}

fn evaluar(inicio: usize, casos: &[&str]) {
    assert!(!casos.is_empty());
    let [x0, y0, x1, y1] = Z;
    let dentro = |x, y| (x0..x1).contains(&x) && (y0..y1).contains(&y);
    let mut total = 0;
    for (n, nombre) in casos.iter().enumerate() {
        let verdad: Vec<u8> = (0..W * H)
            .flat_map(|i| {
                let [r, g, b] = modelo(inicio + n, i % W, i / W);
                [r, g, b, 255]
            })
            .collect();
        for tapa in [[0, 0, 0, 255], [250, 30, 180, 255]] {
            let mut oculta = verdad.clone();
            for (i, p) in oculta.chunks_exact_mut(4).enumerate() {
                if dentro(i % W, i / W) {
                    p.copy_from_slice(&tapa);
                }
            }
            let mut e = zonas::escena(&oculta, W, H);
            assert!(e.lienzo.px == oculta, "entrada alterada");
            assert!(e.borrar_zona(Z.map(|a| a as f64)) > 0);
            e.repintar();
            let resultado = e.lienzo.px.clone();
            assert_eq!(resultado.len(), verdad.len());
            let mut errores = 0;
            for (i, (p, q)) in resultado.chunks_exact(4).zip(verdad.chunks_exact(4)).enumerate() {
                if dentro(i % W, i / W) {
                    errores += usize::from(p != q);
                } else {
                    assert_eq!(p, q, "cambio fuera de la zona");
                }
            }
            println!(
                "{nombre} con oclusión {:?}: {errores}/{} píxeles distintos",
                tapa,
                (x1 - x0) * (y1 - y0)
            );
            total += errores;
            assert_eq!(e.comprobar().0, 0);
            assert!(e.deshacer());
            e.repintar();
            assert!(e.lienzo.px == oculta);
            assert!(e.rehacer());
            e.repintar();
            assert!(e.lienzo.px == resultado);
        }
    }
    assert_eq!(total, 0, "píxeles distintos del fondo oculto");
}
