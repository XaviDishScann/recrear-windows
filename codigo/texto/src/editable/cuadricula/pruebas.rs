use super::*;
use crate::editable::{EscenaDoc, Geo, pintar};
use crate::fuentes::Familia;
use crate::svg_editable::svg;
use recrear_nucleo::nucleo::Result_;
use serde_json::{Value, json};
use std::{path::PathBuf, sync::Arc};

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

#[test]
#[ignore = "requiere RECREAR_PANEL_GLIFOS y RECREAR_FUENTES"]
fn panel_de_dibujo() {
    let dir = PathBuf::from(std::env::var_os("RECREAR_PANEL_GLIFOS").unwrap());
    let fuentes = PathBuf::from(std::env::var_os("RECREAR_FUENTES").unwrap());
    let cat = if fuentes.is_file() {
        let datos = std::fs::read(fuentes).unwrap();
        let mut fam = Familia::de_bytes("Cara local", 400, false, &datos).expect("Cara ilegible");
        fam.incrustable = false;
        Catalogo {
            familias: vec![Arc::new(fam)],
        }
    } else {
        Catalogo::cargar(&fuentes)
    };
    let casos: Vec<Value> =
        serde_json::from_slice(&std::fs::read(dir.join("casos.json")).unwrap()).unwrap();
    let mut tipos = Tipos::default();
    let mut registro = vec![];
    for (i, c) in casos.iter().enumerate() {
        let abrir = |nom: &str| {
            let im = recrear_nucleo::entrada::abrir_archivo(&dir.join(format!("{i}_{nom}.png")))
                .unwrap();
            assert_eq!((im.w, im.h), (190, 48));
            Img {
                w: im.w,
                h: im.h,
                rgba: im.rgba,
            }
        };
        let antes = abrir("antes");
        let [x, y, r, b] = std::array::from_fn(|k| c["caja"][k].as_f64().unwrap());
        let mut e = caja(
            c["familia"].as_str().unwrap(),
            c["peso"].as_u64().unwrap() as u16,
            c["tam"].as_f64().unwrap(),
            c["a"].as_str().unwrap(),
            [(x + r) / 2., (y + b) / 2., r - x, b - y, 0.],
        );
        let cara = cara_caja(&cat, &e).expect("Falta la fuente del panel");
        assert_eq!(cara.wt, e.wt);
        for lado in ["a", "b"] {
            let glifos = cara.componer(c[lado].as_str().unwrap(), false);
            assert!(
                !glifos.glifos.is_empty() && glifos.glifos.iter().all(|g| g.gid != 0),
                "Faltan glifos en el caso {i}, lado {lado}"
            );
        }
        let propuesta = estimar(&e, &antes, &cat, &mut tipos);
        e.segs = vec![c["b"].as_str().unwrap().into()];
        let mut sc = escena();
        sc.cajas.push(e);
        let libre = pintar(&sc, &cat, 1.).2;
        sc.cajas[0].raster = propuesta;
        let candidata = pintar(&sc, &cat, 1.).2;
        let ideal = abrir("despues");
        let error = |px: &[u8]| -> u64 {
            px.iter()
                .zip(&ideal.rgba)
                .map(|(a, b)| a.abs_diff(*b) as u64)
                .sum()
        };
        let objetivo = |px: &[u8]| -> u64 {
            px.chunks_exact(4)
                .zip(ideal.rgba.chunks_exact(4))
                .zip(antes.rgba.chunks_exact(4))
                .filter(|((_, a), b)| (0..3).any(|k| a[k].abs_diff(b[k]) >= 16))
                .map(|((s, a), _)| (0..3).map(|k| s[k].abs_diff(a[k]) as u64).sum::<u64>())
                .sum()
        };
        registro.push(json!({"i":i,"activo":sc.cajas[0].raster.is_some(),"base":error(&libre),"candidato":error(&candidata),
            "antes":error(&antes.rgba),"objetivo":[objetivo(&antes.rgba),objetivo(&libre),objetivo(&candidata)]}));
    }
    assert!(!registro.is_empty());
    std::fs::write(
        dir.join("datos.json"),
        serde_json::to_vec_pretty(&registro).unwrap(),
    )
    .unwrap();
}
