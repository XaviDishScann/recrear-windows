//! Reserva separada del panel de diez fondos. Las entradas del editor contienen
//! solo la imagen tapada. La vista limpia se conserva fuera de Estudio.
#[path = "comun/zonas.rs"]
mod zonas;

use recrear_nucleo::entrada::abrir_archivo;
use std::path::Path;

type Color = [u8; 4];
const W: usize = 252;
const H: usize = 232;

fn sintetica(grupo: &str, variante: usize) -> Vec<u8> {
    let color = |x: usize, y: usize| -> Color {
        let (u, v) = [
            (122.0, 108.0),
            (119.5, 120.0),
            (138., 108.5),
            (117.5, 125.5),
        ][variante];
        let d = ((x as f64 - u).powi(2) + (y as f64 - v).powi(2)).sqrt();
        match grupo {
            "tinta" => {
                let p = [14, 16, 21, 25][variante];
                let t = (3 * x + (variante + 1) * y + (y / 29) * 7) % p;
                [if t < 5 { 23 } else { 201 }, (t * 7) as u8, 45, 255]
            }
            "teselas" => {
                let q = [17, 23, 27, 19][variante];
                let t = (x / 7 + x * 3 + y + (x / 32) * 4) % q;
                [if t == 1 { 240 } else { 100 }, (t * 6) as u8, 151, 255]
            }
            "radial" => {
                let t = (d * [0.5, 1., 0.75, 1.25][variante]).round() as u8;
                [t + 12, 253 - t, t + 7, 255]
            }
            "rampa" => {
                let z = ((x + (variante + 2) * y) as f64 / (variante + 3) as f64).round() as u8;
                [z, 252 - z, 215, 255]
            }
            "ruido" => {
                let mut r = ((x + W * y) as u32).wrapping_add(40369 * (variante as u32 + 1));
                r = (r ^ (r >> 17)).wrapping_mul(0xed5ad4bb);
                r = (r ^ (r >> 11)).wrapping_mul(0xac4c1b51);
                let t = ((x + y) / 5 + 67) as u8 + (r >> 27) as u8;
                [t, 235 - t, t + 22, 255]
            }
            _ => unreachable!(),
        }
    };
    (0..W * H).flat_map(|i| color(i % W, i / W)).collect()
}

fn natural(i: usize) -> Vec<u8> {
    let (p, x, y) = [
        ("imagenes/controlnet_hombre.png", 90, 480),
        ("imagenes/controlnet_pajaro.png", 218, 461),
        ("fase3/castillo_foto.jpg", 170, 202),
        ("fase4/plano_borde.jpg", 353, 131),
    ][i];
    let ruta = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../prueba")
        .join(p);
    let im = abrir_archivo(&ruta).unwrap();
    (y..y + H)
        .flat_map(|j| {
            let offset = (j * im.w + x) * 4;
            im.rgba[offset..offset + W * 4].iter().copied()
        })
        .collect()
}

#[test]
#[ignore = "medición explícita con y sin MI-GAN"]
fn reserva() {
    let motor = std::env::var("RECREAR_SIN_RELLENO_NN").unwrap();
    assert!(matches!(motor.as_str(), "0" | "1"));
    assert_eq!(recrear_texto::relleno_nn::global().is_some(), motor == "0");
    for clase in ["tinta", "teselas", "radial", "rampa", "ruido", "natural"] {
        for variante in 0..4 {
            let verdad = if clase == "natural" {
                natural(variante)
            } else {
                sintetica(clase, variante)
            };
            let zona = [
                [94, 92, 155, 139],
                [100, 85, 166, 144],
                [93, 93, 149, 148],
                [85, 73, 156, 132],
            ][variante];
            let [x0, y0, x1, y1] = zona;
            let dentro = |k| (x0..x1).contains(&(k % W)) && (y0..y1).contains(&(k / W));
            let mut tapada = verdad.clone();
            for (k, p) in tapada.chunks_exact_mut(4).enumerate() {
                if dentro(k) {
                    p.copy_from_slice(if k % 3 == 0 {
                        &[31, 32, 23, 255]
                    } else {
                        &[219, 25, 67, 255]
                    });
                }
            }
            let mut e = zonas::escena(&tapada, W, H);
            assert_eq!(e.lienzo.px, tapada);
            assert!(e.borrar_zona(zona.map(|n| n as f64)) > 0);
            e.repintar();
            assert_eq!(e.comprobar().0, 0);
            let (mut distintos, mut rango, mut error, mut fuera) = (0, 0, 0u64, 0);
            for (k, (p, q)) in verdad
                .chunks_exact(4)
                .zip(e.lienzo.px.chunks_exact(4))
                .enumerate()
            {
                if dentro(k) {
                    distintos += usize::from(p != q);
                    rango += usize::from((0..3).all(|j| p[j].abs_diff(q[j]) <= 8));
                    error += (0..3).map(|j| p[j].abs_diff(q[j]) as u64).sum::<u64>();
                } else {
                    fuera += usize::from(p != q);
                }
            }
            let total = (x1 - x0) * (y1 - y0);
            assert_eq!(fuera, 0);
            let salida = e.lienzo.px.clone();
            assert!(e.deshacer());
            e.repintar();
            assert_eq!(e.lienzo.px, tapada);
            assert!(e.rehacer());
            e.repintar();
            assert_eq!(e.lienzo.px, salida);
            println!(
                "\nRESERVA\t{clase}\t{variante}\t{total}\t{}\t{rango}\t{error}\t{fuera}",
                total - distintos
            );
        }
    }
}
