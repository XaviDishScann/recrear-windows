use super::*;
use crate::editable::{EscenaDoc, Geo, pintar};
use crate::fuentes::Familia;
use crate::svg_editable::svg;
use recrear_nucleo::nucleo::Result_;
use std::sync::Arc;

fn escena() -> EscenaDoc {
    EscenaDoc::de(&Result_ {
        w: 190,
        h: 48,
        background: "#FFFFFF".into(),
        inks: vec![],
        order: vec![],
        elements: vec![],
        sigma: 0.,
        tau: 0.,
        tintas: 0,
        descartadas: vec![],
        added: 0,
        tol: 0.,
    })
}

fn caja(fam: &str, peso: u16, tam: f64, texto: &str, p: [f64; 5]) -> Caja {
    let mut e = Caja::nueva(10., 33., fam, peso, tam, "#153763", 0., texto);
    e.is_doc = true;
    e.doc_geo.push(Geo {
        p,
        size: tam,
        fill: e.fill.clone(),
        bg: "#FFFFFF".into(),
    });
    e
}

#[test]
fn evita_regiones_incompatibles() {
    let mut e = caja("Inter", 400, 14., "01234", [31., 28., 43., 12., 0.]);
    assert!(apta(&e));
    e.tracking = 1.;
    assert!(!apta(&e));
    e.tracking = 0.;
    e.esc = 0.8;
    assert!(!apta(&e));
    e.esc = 1.;
    e.size = 14.25;
    assert!(!apta(&e));
    e.size = 14.;
    e.segs[0].push('\n');
    assert!(!apta(&e));
}

#[test]
fn conserva_vectores_y_no_modifica_el_svg() {
    let datos = include_bytes!("../../../../app/fuentes/Inter-Regular.otf");
    let cat = Catalogo {
        familias: vec![Arc::new(
            Familia::de_bytes("Inter", 400, false, datos).unwrap(),
        )],
    };
    let mut sc = escena();
    sc.cajas
        .push(caja("Inter", 400, 14., "482.61", [32., 28., 46., 12., 0.]));
    let (w, h, rgba) = pintar(&sc, &cat, 1.);
    let src = Img { w, h, rgba };
    let e = &sc.cajas[0];
    // Un original vectorial ya exacto no debe cambiar de renderizador.
    let mut tipos = Tipos::default();
    assert!(estimar(e, &src, &cat, &mut tipos).is_none());
    let xml = svg(&sc, &cat);
    let cara = cara_caja(&cat, e).unwrap();
    let tipo = tipos.obtener(&cara, false, 0).unwrap();
    sc.cajas[0].raster = Some(Perfil {
        cara: tipo,
        trozo: 0,
        tam: e.size,
        familia: e.font.clone(),
        peso: e.wt,
        it: false,
        modo: FontHinting::Normal,
        dy: 0.,
    });
    let vivo = svg(&sc, &cat);
    assert_eq!(vivo, xml);
    assert!(vivo.contains(">482.61</text>"));
    assert!(!vivo.contains("<image"));
    let salida = pintar(&sc, &cat, 1.).2;
    assert!(salida.chunks_exact(4).any(|p| p[0] < 160 && p[0] < p[2]));
    let grande = pintar(&sc, &cat, 2.).2;
    sc.cajas[0].raster = None;
    assert_eq!(grande, pintar(&sc, &cat, 2.).2);
}
