//! Solo para pruebas locales con fotografías originales.
//! Las marcas simuladas conocen la máscara y nunca son una prueba automática.
use crate::{
    capas::{Metodo, Plano, comparar},
    trabajo,
};
use std::path::PathBuf;

fn banco() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../salida/validar-limites/banco-alta")
}

fn fotos() -> Vec<PathBuf> {
    let mut paths = std::fs::read_dir(banco().join("images"))
        .unwrap()
        .map(|p| p.unwrap().path())
        .filter(|p| {
            p.file_name().unwrap().to_string_lossy().starts_with("VD_")
                && p.extension().is_some_and(|e| e == "jpg")
        })
        .collect::<Vec<_>>();
    paths.sort();
    assert_eq!(paths.len(), 10);
    paths
}

#[test]
#[ignore = "requiere las fotos VD locales"]
fn controles_revision_real() {
    let doc = trabajo::abrir_nivel(&fotos()[0], 1, 1).unwrap();
    let plano = Plano::nuevo_con_metodo(&doc, 8, Metodo::Interiores).unwrap();
    let inicial = plano.propietarios(None);
    let j = inicial.iter().position(|&v| v == 1).unwrap();
    let (x, y) = ((j % plano.w) as i32, (j / plano.w) as i32);
    let par = [[x, y, 2], [x, y, 1]];
    assert!(
        plano
            .clone()
            .proponer_revision(1, 1, &par, 0, false)
            .is_err()
    );
    assert!(
        plano
            .clone()
            .proponer_revision(1, 0, &[[-1, y, 1]], 0, false)
            .is_err()
    );
    let simple = plano
        .clone()
        .proponer_revision(1, 0, &par, 0, false)
        .unwrap();
    assert_eq!(simple.cuenta, [1, 0]);
    let cambio = simple.plano.propietarios(None);
    assert_eq!(cambio[j], 2);
    assert_eq!(
        inicial.iter().zip(&cambio).filter(|(a, b)| a != b).count(),
        1
    );
    let vuelta = simple
        .plano
        .proponer_revision(1, 0, &[[x, y, 2]], 0, false)
        .unwrap();
    assert_eq!(inicial, vuelta.plano.propietarios(None));
    let guiada = plano
        .clone()
        .proponer_revision(1, 0, &par, 16, true)
        .unwrap();
    assert_eq!(guiada.plano.propietarios(None)[j], 2);
    assert_eq!(guiada.plano.componer(None), plano.componer(None));
    assert_eq!(inicial, plano.propietarios(None));
    assert!(guiada.cambios.iter().enumerate().all(|(i, &k)| k == 0
        || inicial[i] <= 2
            && (i % plano.w).abs_diff(x as usize) <= 16
            && (i / plano.w).abs_diff(y as usize) <= 16));
    let unica = Plano::nuevo_con_metodo(&doc, 1, Metodo::Regiones).unwrap();
    let mut partes = unica
        .clone()
        .proponer_corte(0, &[[0, 0, 2], [x + 1, y + 1, 1]], false, false)
        .unwrap();
    assert_eq!(partes.plano.capas.len(), 2);
    assert_eq!(partes.cuenta[0], partes.plano.capas[1].area);
    assert_eq!(partes.plano.componer(None), unica.componer(None));
    partes.plano.capas[0].opacidad = 64;
    assert!(
        partes
            .plano
            .proponer_revision(1, 0, &par, 8, false)
            .is_err()
    );
}

// El simulador marca el centro de un error usando distancia Manhattan al acierto
// más próximo. Solo las coordenadas y el tipo del clic llegan al editor.
fn centro(real: &[u8], mapa: &[u8], w: usize) -> usize {
    let mut d = vec![u32::MAX / 2; mapa.len()];
    for i in 0..d.len() {
        if real[i] == mapa[i] {
            d[i] = 0;
            continue;
        }
        if i >= w {
            d[i] = d[i].min(d[i - w] + 1);
        }
        if i % w != 0 {
            d[i] = d[i].min(d[i - 1] + 1);
        }
    }
    for i in (0..d.len()).rev() {
        if i + w < d.len() {
            d[i] = d[i].min(d[i + w] + 1);
        }
        if (i + 1) % w != 0 {
            d[i] = d[i].min(d[i + 1] + 1);
        }
    }
    d.iter().enumerate().max_by_key(|(_, x)| *x).unwrap().0
}

#[test]
#[ignore = "mide asistencia simulada en VD, usa las referencias para colocar los clics"]
fn cinco_correcciones_vd() {
    simular(false)
}

#[test]
#[ignore = "simula cinco pares de marcas junto a fronteras omitidas de VD"]
fn cinco_pares_vd() {
    simular(true)
}

// Para aislar el efecto de guiar los dos lados, buscar un borde visible
// que falte. No se transfiere su posición al editor. Los dos clics se
// sitúan a tres muestras a cada lado y lejos de clics anteriores.
fn par_omitido(
    base: &Plano,
    real: &[u8],
    pred: &[u8],
    pts: &[[i32; 3]],
    radio: usize,
) -> Option<[usize; 2]> {
    let (w, h) = (base.w, base.h);
    let mut mayor = None;
    let mut mejor = 0;
    for y in 4..h - 4 {
        for x in 4..w - 4 {
            let i = y * w + x;
            for d in [1, w] {
                if real[i] == real[i + d] || pred[i] != pred[i + d] {
                    continue;
                }
                let par = [i - 3 * d, i + 4 * d];
                if real[par[0]] != real[i]
                    || real[par[1]] != real[i + d]
                    || par.iter().all(|&j| real[j] == pred[j])
                {
                    continue;
                }
                let contraste = (0..3)
                    .map(|c| {
                        u32::from(
                            base.referencia[4 * i + c].abs_diff(base.referencia[4 * (i + d) + c]),
                        )
                    })
                    .sum::<u32>();
                if contraste <= mejor
                    || pts.iter().any(|&[a, b, _]| {
                        x.abs_diff(a as usize) + y.abs_diff(b as usize) < 2 * radio
                    })
                {
                    continue;
                }
                mejor = contraste;
                mayor = Some(par);
            }
        }
    }
    mayor
}

fn simular(pares: bool) {
    for foto in fotos() {
        let doc = trabajo::abrir_nivel(&foto, 1, 1).unwrap();
        let base = Plano::nuevo_con_metodo(&doc, 2, Metodo::Interiores).unwrap();
        assert_eq!(base.capas.len(), 2);
        let (w, h) = (base.w, base.h);
        let ruta = banco()
            .join("masks")
            .join(foto.file_name().unwrap())
            .with_extension("png");
        let (px, paso) = comparar::leer_png(&ruta, w, h).unwrap();
        let real = px
            .chunks_exact(paso)
            .map(|p| if p[0] > 0 { 2u8 } else { 1 })
            .collect::<Vec<_>>();
        drop(px);
        let medir = |p: &Plano| {
            let r = p.medir_limites(&ruta).unwrap();
            let f1 = 200. * r.tp as f64 / (2 * r.tp + r.fp + r.omitidos) as f64;
            let m = p.propietarios(None);
            let mut inter = 0usize;
            let mut union = 0usize;
            for (&a, &b) in m.iter().zip(&real) {
                inter += usize::from(a == 2 && b == 2);
                union += usize::from(a == 2 || b == 2);
            }
            (f1, 100. * inter as f64 / union as f64)
        };
        let mut borrador = base.clone();
        let antes = medir(&base);
        let mut pts = Vec::new();
        let radio = if pares { 32 } else { (w.min(h) / 8).min(384) };
        for _ in 0..5 {
            let mapa = borrador.propietarios(None);
            if mapa == real {
                break;
            }
            let marca = |i: usize| {
                [
                    (i % w) as i32,
                    (i / w) as i32,
                    if real[i] == 2 { 1 } else { 2 },
                ]
            };
            if pares {
                let Some(par) = par_omitido(&base, &real, &mapa, &pts, radio) else {
                    break;
                };
                pts.extend(par.map(marca));
            } else {
                pts.push(marca(centro(&real, &mapa, w)));
            }
            let v = base
                .clone()
                .proponer_revision(1, 0, &pts, radio, false)
                .unwrap();
            borrador = v.plano;
            let corregido = borrador.propietarios(None);
            for &[x, y, t] in &pts {
                assert_eq!(
                    corregido[y as usize * w + x as usize],
                    if t == 1 { 2 } else { 1 }
                );
            }
        }
        assert_eq!(base.componer(None), borrador.componer(None));
        let despues = medir(&borrador);
        println!(
            "{},{},{},{},{:.7},{:.7},{:.7},{:.7}",
            if pares { "PARES" } else { "ASISTIDA" },
            foto.file_stem().unwrap().to_string_lossy(),
            pts.len(),
            radio,
            antes.0,
            despues.0,
            antes.1,
            despues.1
        );
    }
}

// El control usa el mismo coste geodésico y la misma energía, calculados
// en el lienzo entero. No compara el resultado con etiquetas de entrenamiento.
#[test]
fn recortes_coinciden_con_lienzo_real() {
    for nombre in ["castillo_foto.jpg", "openmoji_castillo.png"] {
        let ruta = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("comprobar")
            .join(nombre);
        let doc = trabajo::abrir_nivel(&ruta, 0, 1).unwrap();
        let p = Plano::nuevo_con_metodo(&doc, 2, Metodo::Regiones).unwrap();
        assert_eq!(p.capas.len(), 2);
        let (w, h) = (p.w, p.h);
        let original = p.componer(None);
        let mapa = p.propietarios(None);
        let visibles: Vec<_> = mapa
            .iter()
            .enumerate()
            .filter_map(|(j, &m)| (m != 0).then_some(j))
            .collect();
        let punto = |i: usize| [(i % w) as i32, (i / w) as i32, 3 - i32::from(mapa[i])];
        let centro = visibles[visibles.len() / 2];
        let mut opuesta = punto(centro);
        opuesta[2] = 3 - opuesta[2];
        let guias = [
            punto(visibles[0]),
            opuesta,
            punto(visibles[visibles.len() / 2 + 1]),
            punto(centro),
            punto(*visibles.last().unwrap()),
        ];
        for (r, afinar) in [(0, true), (22, false), (22, true)] {
            let mut marcas = vec![0; w * h];
            for &[x, y, m] in &guias {
                marcas[y as usize * w + x as usize] = m as u8;
            }
            let destino = crate::grafo_capas::correccion(&original, w, h, &marcas, r).unwrap();
            let mut base: Vec<_> = mapa.iter().map(|&m| u8::from(m == 1)).collect();
            for (j, &m) in destino.iter().enumerate() {
                if m != 0 {
                    base[j] = u8::from(m == 1);
                } else {
                    marcas[j] = 2 - base[j];
                }
            }
            if afinar && r > 0 {
                crate::variacional::guiada(&original, w, h, &marcas, &mut base).unwrap();
            }
            let propuesta = p
                .clone()
                .proponer_revision(0, 1, &guias, r, afinar)
                .unwrap();
            let final_ = propuesta.plano.propietarios(None);
            let distintos = base
                .iter()
                .zip(&final_)
                .filter(|(m, v)| **m != u8::from(**v == 1))
                .count();
            assert_eq!(distintos, 0);
            assert!(original == propuesta.plano.componer(None));
            assert_eq!(final_[centro], 3 - mapa[centro]);
            assert!(propuesta.area_calculada < w * h / 10);
            if r == 0 {
                assert_eq!(propuesta.area_calculada, 4);
            }
            for (j, &d) in propuesta.cambios.iter().enumerate() {
                assert_eq!(d != 0, mapa[j] != final_[j]);
                if d != 0 {
                    assert_eq!(d, final_[j]);
                    assert_ne!(destino[j], 0);
                }
            }
            eprintln!(
                "{nombre}, radio {r}, ajuste {afinar}, área {}/{} px, cambios {:?}, {distintos} discrepancias",
                propuesta.area_calculada,
                w * h,
                propuesta.cuenta
            );
        }
        if nombre.ends_with(".png") {
            let j = mapa
                .iter()
                .position(|&m| m == 0)
                .expect("La imagen tiene transparencia");
            assert!(
                p.clone()
                    .proponer_revision(0, 1, &[[(j % w) as i32, (j / w) as i32, 1]], 5, true)
                    .is_err()
            );
        }
        assert!(
            p.clone()
                .proponer_revision(0, 1, &guias, 769, true)
                .is_err()
        );
        assert!(p.clone().proponer_revision(0, 1, &[], 5, false).is_err());
    }
}
