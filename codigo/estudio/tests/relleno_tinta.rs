//! Una segunda serie fijada tras probar el modelo geométrico. Usa la
//! luminancia de recortes naturales. No es un ensayo JPEG tras el tintado.
#[path = "comun/zonas.rs"]
mod zonas;

use recrear_nucleo::entrada::abrir_archivo;
use std::path::Path;

#[test]
#[ignore = "requiere MI-GAN"]
fn tintas() {
    assert!(recrear_texto::relleno_nn::global().is_some());
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../prueba");
    let n = 182usize;
    for (j, (ruta, x, y)) in [
        ("imagenes/controlnet_hombre.png", 310, 210),
        ("imagenes/controlnet_pajaro.png", 220, 117),
        ("fase3/castillo_foto.jpg", 123, 219),
        ("fase4/plano_borde.jpg", 324, 218),
    ]
    .iter()
    .enumerate()
    {
        let im = abrir_archivo(&base.join(ruta)).unwrap();
        let tonos = (0..n * n)
            .map(|i| {
                let f = 4 * ((i / n + y) * im.w + x + i % n);
                let c = &im.rgba[f..f + 3];
                ((u16::from(c[0]) * 77 + u16::from(c[1]) * 150 + u16::from(c[2]) * 29 + 128) / 256)
                    as u8
            })
            .collect::<Vec<_>>();
        for tinta in 0..2 {
            let color = |v: &u8| match tinta {
                0 => [*v, *v, *v, 255],
                _ => [255 - *v, *v, 56, 255],
            };
            let verdad = tonos.iter().flat_map(color).collect::<Vec<_>>();
            let dentro = |i| (65..118).contains(&(i % n)) && (56..121).contains(&(i / n));
            let mut entrada = verdad.clone();
            for (i, c) in entrada.chunks_exact_mut(4).enumerate() {
                if dentro(i) {
                    c.copy_from_slice(&[210, 23, 176, 255]);
                }
            }
            let mut e = zonas::escena(&entrada, n, n);
            assert!(e.lienzo.px == entrada);
            assert!(e.borrar_zona([65., 56., 118., 121.]) > 0);
            e.repintar();
            let (mut exactos, mut proximos, mut error, mut ajenos) = (0, 0, 0u64, 0);
            for (i, (p, q)) in verdad
                .chunks_exact(4)
                .zip(e.lienzo.px.chunks_exact(4))
                .enumerate()
            {
                if !dentro(i) {
                    assert_eq!(p, q);
                    continue;
                }
                exactos += usize::from(p == q);
                proximos += usize::from((0..3).all(|j| p[j].abs_diff(q[j]) <= 8));
                error += (0..3).map(|j| p[j].abs_diff(q[j]) as u64).sum::<u64>();
                ajenos += usize::from(color(&q[1]) != q);
            }
            assert_eq!(e.comprobar().0, 0);
            assert!(e.deshacer());
            e.repintar();
            assert!(e.lienzo.px == entrada);
            println!("\nTINTA\t{j}\t{tinta}\t3445\t{exactos}\t{proximos}\t{error}\t{ajenos}");
        }
    }
}
