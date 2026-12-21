//! Escena de prueba que solo recibe los píxeles ya tapados.
use recrear_estudio::Estudio;
use recrear_texto::editable::{CAPA_REC, EscenaDoc, Pieza};
use std::{collections::BTreeMap, sync::Arc};

pub fn escena(oculta: &[u8], w: usize, h: usize) -> Estudio {
    let mut mapa: BTreeMap<[u8; 3], Vec<i32>> = BTreeMap::new();
    for (i, p) in oculta.chunks_exact(4).enumerate() {
        let (x, y) = ((i % w) as i32, (i / w) as i32);
        let r = mapa.entry([p[0], p[1], p[2]]).or_default();
        let l = r.len();
        if l > 0 && r[l - 2] == y && r[l - 3] + r[l - 1] == x {
            r[l - 1] += 1;
        } else {
            r.extend([x, y, 1]);
        }
    }
    let piezas = mapa
        .into_iter()
        .enumerate()
        .map(|(k, ([r, g, b], runs))| Pieza {
            id: format!("e{k}"),
            uid: format!("u{k}"),
            z: k as f64,
            fill: format!("#{r:02X}{g:02X}{b:02X}"),
            bb: [0.0, 0.0, w as f64, h as f64],
            paths: vec![],
            layer: CAPA_REC,
            doc_of: None,
            del: false,
            runs: Some(runs),
            fondo: None,
            doc_cover: None,
            doc_layer: None,
            by: "mano",
            exacta: false,
        })
        .collect();
    let sc = EscenaDoc {
        w: w as f64,
        h: h as f64,
        background: "#FFFFFF".into(),
        piezas,
        cajas: vec![],
        doc: None,
        orig: None,
        masc: Default::default(),
        pend: vec![],
        n_fondo: 0,
        prob_texto: None,
    };
    Estudio::nuevo(sc, Arc::new(oculta.to_vec()), None)
}
