//! Validación cruzada con glifos y posiciones de HarfBuzz nativo. Los archivos
//! se generan fuera del repositorio según pruebas/benchmarks-texto/abierto.
#[allow(dead_code)]
mod comun;
use recrear_estudio::Estudio;
use recrear_texto::{
    editable::{self as ed, Caja, Giro},
    fuentes::{Catalogo, Familia},
};
use std::{collections::BTreeMap, env, fs, sync::Arc};

#[test]
#[ignore = "requiere RECREAR_FUENTE_BIDI y RECREAR_REFERENCIA_BIDI"]
fn glifos_y_cursor_contra_harfbuzz() {
    let bytes = fs::read(env::var_os("RECREAR_FUENTE_BIDI").unwrap()).unwrap();
    let fuente = Familia::de_bytes("Local", 400, false, &bytes).unwrap();
    let cat = Arc::new(Catalogo {
        familias: vec![Arc::new(fuente)],
    });
    let cara = cat.cara("Local", 400).unwrap();
    let upem = cara.trozos[0].upem();
    let tsv = fs::read_to_string(env::var_os("RECREAR_REFERENCIA_BIDI").unwrap()).unwrap();
    let mut referencias = BTreeMap::<_, Vec<[i32; 6]>>::new();
    for linea in tsv.lines() {
        let mut campos = linea.split('\t');
        let texto = campos.next().unwrap();
        let fila = std::array::from_fn(|_| campos.next().unwrap().parse().unwrap());
        assert!(campos.next().is_none());
        referencias.entry(texto).or_default().push(fila);
    }
    assert_eq!(referencias.len(), 7);
    let (mut glifos, mut clics) = (0, 0);
    for (texto, referencia) in referencias {
        let comp = cara.componer(texto, false);
        assert_eq!(comp.glifos.len(), referencia.len(), "{texto}");
        for (g, &[indice, gid, origen, x, y, _]) in comp.glifos.iter().zip(&referencia) {
            assert_eq!((g.ch, g.gid), (indice as u32, gid as u32), "{texto}");
            for (real, esperado) in [(g.origen, origen), (g.x, x), (g.y, y)] {
                assert!((real * upem - esperado as f32).abs() < 0.01, "{texto}");
            }
            glifos += 1;
        }
        let rtl = referencia[0][0] > referencia.last().unwrap()[0];
        for angulo in [-14.0_f64, 0.0, 11.0] {
            for ws in [0.0, 6.0] {
                let mut sc = comun::vacia();
                let mut c = Caja::nueva(210., 75., "Local", 400, 24., "#113322", 0., texto);
                c.anchor = "center";
                c.ws = ws;
                c.esc = 0.85;
                c.t = Some(Giro {
                    dx: 3.5,
                    dy: -2.5,
                    rot: angulo,
                });
                let m = ed::maquetar(&c, &cat);
                c.bb = m.caja;
                let (cx, cy) = (c.bb[0] + c.bb[2] / 2., c.bb[1] + c.bb[3] / 2.);
                let (s, cos) = angulo.to_radians().sin_cos();
                sc.cajas.push(c);
                let mut estudio =
                    Estudio::nuevo(sc, Arc::new(vec![255; 420 * 144 * 4]), Some(cat.clone()));
                let lin = &m.lines[0];
                let r = &lin.runs[0];
                let mut espacios = 0;
                // Se usan avances del archivo de referencia y orientación conocida,
                // sin pedir al editor que proporcione los puntos donde pulsar.
                for grupo in referencia.chunk_by(|a, b| a[0] == b[0]) {
                    let k = grupo[0][0] as usize;
                    let avance: i32 = grupo.iter().map(|g| g[5]).sum();
                    let pos = grupo[0][2] + if rtl { avance } else { 0 };
                    let espacio = usize::from(texto.chars().nth(k) == Some(' '));
                    let anteriores = if rtl { espacios + espacio } else { espacios };
                    espacios += espacio;
                    let x = r.x + pos as f64 / upem as f64 * 0.85 * r.size + anteriores as f64 * ws
                        - cx;
                    let y = lin.y + (lin.desc - lin.asc) / 2.0 - cy;
                    let p = (cx + 3.5 + x * cos - y * s, cy - 2.5 + x * s + y * cos);
                    assert_eq!(estudio.letra_en(0, p), Some(k), "{texto}, índice {k}");
                    estudio.editar_texto(0, Some(k));
                    let [a, b, u, v] = estudio.cursor_texto().unwrap();
                    assert!(
                        ((a + u) / 2.0 - p.0).hypot((b + v) / 2.0 - p.1) < 0.001,
                        "{texto}, índice {k}"
                    );
                    clics += 1;
                }
            }
        }
    }
    println!("{glifos} glifos y {clics} posiciones de cursor verificadas");
}

#[test]
#[ignore = "requiere RECREAR_FUENTE_BIDI"]
fn interletraje_con_cambio_de_sentido() {
    let bytes = fs::read(env::var_os("RECREAR_FUENTE_BIDI").unwrap()).unwrap();
    let fuente = Familia::de_bytes("Local", 400, false, &bytes).unwrap();
    let cara = fuente.cara(400).unwrap();
    let s = "ABC אב 42";
    let t = cara.componer(s, true);
    assert_eq!(
        t.glifos.iter().map(|g| g.ch).collect::<Vec<_>>(),
        [0, 1, 2, 3, 7, 8, 6, 5, 4]
    );
    let p = cara.posiciones(s, 32., 1.5, 7.);
    for (i, &k) in [0, 1, 2, 3, 7, 8, 9, 6, 5, 4].iter().enumerate() {
        let origen = t.glifos.get(i).map_or(t.avance, |g| g.origen);
        let x = origen as f64 * 32.
            + 1.5 * i as f64
            + 7. * (usize::from(i > 3) + usize::from(i > 6)) as f64;
        assert!((x - p[k]).abs() < 1e-5);
    }
    // «C א» deja otras letras intercaladas en la pantalla.
    assert!(cara.trazo_sin_tramo(s, 32., 1.5, 7., 2, 5).is_none());
    let (_, x, y) = cara.trazo_sin_tramo(s, 32., 1.5, 7., 4, 6).unwrap();
    assert!((x - p[6]).abs() < 1e-5 && (y + 1.5 - p[4]).abs() < 1e-5);
}
