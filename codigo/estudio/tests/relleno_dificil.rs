//! Mide por separado los motores con máscara irregular y el editor de zonas rectangulares.
//! Ver pruebas/relleno-dificil para las dos configuraciones y el cómputo por región.
#[path = "comun/zonas.rs"]
mod zonas;

use recrear_nucleo::entrada::{Imagen, abrir_archivo};
use recrear_texto::{fondo, relleno_nn};
use std::path::Path;

const L: usize = 192;
const N: usize = L * L;

fn modo() -> &'static str {
    let motor = match std::env::var("RECREAR_SIN_RELLENO_NN").as_deref() {
        Ok("1") => "parches",
        Ok("0") => "red",
        _ => panic!("Falta indicar si se usa el modelo de relleno"),
    };
    assert_eq!(
        relleno_nn::global().is_some(),
        motor == "red",
        "MI-GAN no está en el estado solicitado"
    );
    motor
}

fn cargar(nombre: &str) -> Imagen {
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../prueba/imagenes");
    abrir_archivo(&base.join(format!("{nombre}.png"))).unwrap()
}

fn recorte(im: &Imagen, x: usize, y: usize) -> Vec<u8> {
    assert!(x + L <= im.w && y + L <= im.h);
    (y..y + L)
        .flat_map(|j| {
            let ini = 4 * (j * im.w + x);
            im.rgba[ini..ini + 4 * L].iter().copied()
        })
        .collect()
}

fn mascara(nombre: &str) -> Vec<u8> {
    let im = cargar(nombre);
    let mut m = vec![0; N];
    for y in 0..L {
        for x in 0..L {
            let tapa = match nombre {
                "skimage_pagina_escaneada" if (16..176).contains(&x) && (80..112).contains(&y) => {
                    im.rgba[4 * ((y - 80 + 7) * im.w + x - 16 + 100)] < 95
                }
                "skimage_texto_escaneado" if (16..176).contains(&x) && (48..144).contains(&y) => {
                    im.rgba[4 * ((y - 48 + 29) * im.w + x - 16 + 148)] < 84
                }
                "openmoji_mariposa" if (42..150).contains(&x) && (42..150).contains(&y) => {
                    let i = (y - 42) * im.h / 108 * im.w + (x - 42) * im.w / 108;
                    im.premul.as_ref().unwrap()[4 * i + 3] > 128
                }
                _ => false,
            };
            if tapa {
                let i = y * L + x;
                for j in [i, i - 1, i + 1, i - L, i + L] {
                    m[j] = 1;
                }
            }
        }
    }
    assert!(
        (300..N / 3).contains(&m.iter().map(|&x| x as usize).sum::<usize>()),
        "{nombre}"
    );
    m
}

fn tapar(verdad: &[u8], m: &[u8]) -> Vec<u8> {
    assert_eq!((verdad.len(), m.len()), (4 * N, N));
    let mut entrada = verdad.to_vec();
    for (i, &oculto) in m.iter().enumerate() {
        if oculto != 0 {
            entrada[4 * i..4 * i + 4].copy_from_slice(&[238, 13, 127, 255]);
        }
    }
    entrada
}

fn medir(motor: &str, caso: &str, verdad: &[u8], m: &[u8], salida: &[u8]) {
    assert_eq!((verdad.len(), salida.len(), m.len()), (4 * N, 4 * N, N));
    let (mut n, mut exactos, mut cercanos, mut fuera, mut abs, mut cuad) = (0, 0, 0, 0, 0u64, 0u64);
    for (i, &oculto) in m.iter().enumerate() {
        let (p, q) = (&verdad[4 * i..4 * i + 4], &salida[4 * i..4 * i + 4]);
        if oculto == 0 {
            fuera += usize::from(p != q);
            continue;
        }
        assert_eq!(p[3], q[3]);
        n += 1;
        let errores = [0, 1, 2].map(|k| p[k].abs_diff(q[k]) as u64);
        exactos += usize::from(p == q);
        cercanos += usize::from(errores.iter().all(|&d| d <= 8));
        for e in errores {
            abs += e;
            cuad += e * e;
        }
    }
    assert!(n > 0 && n < N);
    println!(
        "\nMEDIDA\t{motor}\t{caso}\t{n}\t{exactos}\t{cercanos}\t{abs}\t{cuad}\t{}\t{fuera}",
        N - n
    );
    assert_eq!(fuera, 0);
}

fn rgba(rgb: &[f32]) -> Vec<u8> {
    assert_eq!(rgb.len(), 3 * N);
    assert!(rgb.iter().all(|c| c.is_finite()));
    rgb.chunks_exact(3)
        .flat_map(|p| [p[0].round() as u8, p[1].round() as u8, p[2].round() as u8, 255])
        .collect()
}

#[test]
#[ignore = "Medición explícita con o sin MI-GAN"]
fn mascaras_fotograficas() {
    let motor = modo();
    for (nombre, x, y) in [
        ("hombre", 160, 240),
        ("pajaro", 214, 208),
        ("hombre", 218, 52),
        ("pajaro", 139, 402),
    ] {
        let verdad = recorte(&cargar(&format!("controlnet_{nombre}")), x, y);
        for (forma, fuente) in [
            ("titulo", "skimage_pagina_escaneada"),
            ("manuscrito", "skimage_texto_escaneado"),
            ("silueta", "openmoji_mariposa"),
        ] {
            let m = mascara(fuente);
            let entrada = tapar(&verdad, &m);
            let salida = if let Some(red) = relleno_nn::global() {
                red.rellenar(&entrada, L, L, &m).unwrap()
            } else {
                fondo::rellena(&entrada, &m, None, L, L, None, 2000.0).unwrap()
            };
            let caso = format!("foto_{nombre}_{x}_{forma}");
            medir(motor, &caso, &verdad, &m, &rgba(&salida));
            if motor == "parches" {
                // Control independiente del motor y del selector del editor.
                let mut control: Vec<f32> = entrada
                    .chunks_exact(4)
                    .flat_map(|p| [p[0] as f32, p[1] as f32, p[2] as f32])
                    .collect();
                fondo::armonico(&mut control, &m, L, L);
                medir("armonico", &caso, &verdad, &m, &rgba(&control));
            }
        }
    }
}

fn fondo_de_prueba(n: usize) -> Vec<u8> {
    let color = |x: usize, y: usize| {
        let u = 2 * x + 3 * y;
        let v = 3 * x + 2 * (L - y);
        let tono = match n {
            0 => (x + y) / 2,
            1 => x * x / 500 + y * y / 410,
            2 => match u % 47 {
                0..=3 => 20,
                4..=6 => 78,
                21..=24 => 110,
                _ => 210,
            },
            3 => {
                if u % 13 < 2 || v % 13 < 2 {
                    30
                } else {
                    204
                }
            }
            4 => x % 17 + 5 * (y % 23),
            5 => ((x.abs_diff(96).pow(2) + y.abs_diff(99).pow(2)) as f64).sqrt().round() as usize,
            6 => {
                if (u + usize::from(y > 91) * 7) % 19 < 3 {
                    23
                } else {
                    216
                }
            }
            7 => {
                let mut r = (x + y * L) as u32 + 1234;
                r ^= r << 13;
                r ^= r >> 17;
                r ^= r << 5;
                60 + (x + y) / 5 + (r % 41) as usize
            }
            _ => unreachable!(),
        };
        let t = u8::try_from(tono).unwrap();
        [t, 255 - t, t, 255]
    };
    (0..N).flat_map(|i| color(i % L, i / L)).collect()
}

fn borrar(verdad: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let zona = [62, 65, 130, 127];
    let [x0, y0, x1, y1] = zona;
    let m: Vec<u8> = (0..N)
        .map(|i| u8::from((x0..x1).contains(&(i % L)) && (y0..y1).contains(&(i / L))))
        .collect();
    let entrada = tapar(verdad, &m);
    let mut e = zonas::escena(&entrada, L, L);
    assert!(e.lienzo.px == entrada);
    let n = e.borrar_zona(zona.map(|a| a as f64));
    assert!(n > 0 && e.sel.len() == n);
    e.repintar();
    let salida = e.lienzo.px.clone();
    assert_eq!(e.comprobar().0, 0);
    assert!(e.deshacer());
    e.repintar();
    assert!(e.lienzo.px == entrada);
    assert!(e.rehacer());
    e.repintar();
    assert!(e.lienzo.px == salida);

    (m, salida)
}

#[test]
fn cinco_estructuras_con_verdad_oculta() {
    for n in 0..5 {
        let verdad = fondo_de_prueba(n);
        let (_, salida) = borrar(&verdad);
        assert!(salida == verdad, "estructura {n}");
    }
}

#[test]
#[ignore = "Medición explícita con o sin MI-GAN"]
fn zonas_dificiles() {
    let motor = modo();
    for (n, nombre) in [
        "diagonal",
        "compuesto",
        "bandas",
        "rejilla",
        "mosaico",
        "radial",
        "desfase",
        "grano",
        "hombre",
        "pajaro",
    ]
    .iter()
    .enumerate()
    {
        let verdad = match *nombre {
            "hombre" => recorte(&cargar("controlnet_hombre"), 160, 240),
            "pajaro" => recorte(&cargar("controlnet_pajaro"), 214, 208),
            _ => fondo_de_prueba(n),
        };
        let (m, salida) = borrar(&verdad);
        medir(motor, &format!("zona_{nombre}"), &verdad, &m, &salida);
    }
}
