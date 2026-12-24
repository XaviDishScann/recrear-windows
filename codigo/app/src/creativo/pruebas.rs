use super::*;
use egui::{Event, Pos2, RawInput, Rect, pos2};
fn entorno(t: &mut Taller, ctx: &egui::Context, eventos: Vec<Event>) {
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1280., 820.))),
        events: eventos,
        ..Default::default()
    };
    let out = ctx.run_ui(raw, |ui| {
        assert!(!t.ui(ui));
    });
    assert!(!out.shapes.is_empty());
}
fn pulsar(t: &mut Taller, ctx: &egui::Context, pos: Pos2) {
    for pressed in [true, false] {
        entorno(
            t,
            ctx,
            vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ],
        );
    }
}
#[test]
fn lienzo_real_y_curvas() {
    let mut t = Taller::abrir(None).unwrap();
    let ctx = egui::Context::default();
    t.reemplazar(Escena::nueva(640, 640), None);
    t.agregar(Capa::nueva(
        "Prueba",
        Contenido::Pluma(Trazo::default()),
        640.,
        640.,
        640,
        640,
    ));
    entorno(&mut t, &ctx, vec![]);
    entorno(&mut t, &ctx, vec![]);
    for p in [pos2(462., 460.), pos2(584., 210.), pos2(730., 455.)] {
        pulsar(&mut t, &ctx, p);
    }
    let Contenido::Pluma(c) = &mut t.obra.capas[0].arte else {
        panic!()
    };
    assert_eq!(c.nodos.len(), 3);
    c.suavizar(1);
    c.cerrar = true;
    let svg = t.obra.svg().unwrap();
    assert!(svg.contains(" C"));
    let foto = t.obra.render(1.).unwrap();
    assert!(foto.rgba.chunks_exact(4).any(|px| px[..3] != t.obra.papel));
    t.volver(false);
    assert!(matches!(&t.obra.capas[0].arte,Contenido::Pluma(c) if c.nodos.len()==2));
    t.volver(true);
    assert_eq!(t.obra.svg().unwrap(), svg);
}
#[test]
fn parametros_y_sesion() {
    let mut t = Taller::abrir(None).unwrap();
    t.decoracion(true);
    t.obra.capas[1].geo.giro = 12.75;
    t.obra.capas[1].fx.modo = efectos::Modo::Multiplicar;
    t.obra.capas[1].fx.sombra.activa = true;
    t.obra.capas[1].fx.desgaste = 0.4;
    let b = serde_json::to_vec(&t.obra).unwrap();
    let vuelta: Escena = serde_json::from_slice(&b).unwrap();
    vuelta.validar().unwrap();
    assert_eq!(vuelta, t.obra);
    assert_eq!(vuelta.render(0.25).unwrap(), t.obra.render(0.25).unwrap());
    let svg = vuelta.svg().unwrap();
    assert_eq!(svg.matches("<g id=\"capa-").count(), 2);
    let f = tempfile_svg();
    std::fs::write(&f, &svg).unwrap();
    let c = Capa::importar(&f);
    let _ = std::fs::remove_file(f);
    let importada = Escena::desde(c.unwrap());
    assert!(importada.svg().is_ok());
    t.obra.capas[1].geo.perspectiva_x = 0.2;
    assert!(t.obra.svg().is_err());
    t.obra.capas[1].visible = false;
    assert!(t.obra.svg().is_ok());
}
fn tempfile_svg() -> PathBuf {
    std::env::temp_dir().join(format!(
        "recrear-{}-{}.svg",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}
#[test]
fn rechaza_parametros_corruptos() {
    let mut s = Escena::ejemplo();
    s.capas[0].geo.escala = 0.;
    assert!(s.validar().is_err());
    s = Escena::ejemplo();
    s.w = usize::MAX;
    assert!(s.validar().is_err());
    s = Escena::ejemplo();
    s.capas[0].fx.opacidad = f32::NAN;
    assert!(s.validar().is_err());
}

#[test]
fn cambiar_de_lienzo_descarta_solo_el_historial_anterior() {
    let mut t = Taller::abrir(None).unwrap();
    t.decoracion(true);
    let anterior = t.obra.clone();
    t.atras.push((anterior, 0));
    let (_sender, rx) = std::sync::mpsc::channel();
    t.proceso = Some(rx);
    t.reemplazar(Escena::nueva(1280, 800), None);
    assert!(t.proceso.is_none());
    assert!(t.atras.is_empty());
    assert!(t.adelante.is_empty());
    assert!(!t.cambio());
    t.volver(false);
    assert_eq!(t.obra.w, 1280);
    assert!(t.obra.capas.is_empty());
    assert!(escena::revisar(24001, 30).is_err());
}

#[test]
fn no_carga_recursos_externos_en_svg() {
    let p = tempfile_svg();
    std::fs::write(
        &p,
        r#"<svg xmlns="http://www.w3.org/2000/svg"><image href="file:///desconocida.png"/></svg>"#,
    )
    .unwrap();
    let res = Capa::importar(&p);
    std::fs::remove_file(&p).unwrap();
    assert!(res.is_err());
}

#[test]
fn vector_duplicado_mantiene_independientes_los_degradados() {
    let p = tempfile_svg();
    let xml = r##"<svg width="200" height="40" xmlns="http://www.w3.org/2000/svg"><defs><linearGradient id="g"><stop offset="0" stop-color="#fc0"/><stop offset="1" stop-color="#e26"/></linearGradient></defs><rect width="200" height="40" fill="url(#g)"/></svg>"##;
    std::fs::write(&p, xml).unwrap();
    let c = Capa::importar(&p);
    std::fs::remove_file(p).unwrap();
    let c = c.unwrap();
    let mut s = Escena::desde(c.clone());
    s.capas.push(c);
    let svg = s.svg().unwrap();
    let arbol = roxmltree::Document::parse(&svg).unwrap();
    let ids: Vec<_> = arbol
        .descendants()
        .filter(|x| x.has_tag_name("linearGradient"))
        .filter_map(|x| x.attribute("id"))
        .collect();
    assert_eq!(ids.len(), 2);
    assert_ne!(ids[0], ids[1]);
}

#[test]
fn el_trazo_escala_y_sigue_siendo_editable() {
    let mut t = Trazo::default();
    t.agregar([8., 9.]);
    t.agregar([12., 28.]);
    t.agregar([70., 54.]);
    t.suavizar(1);
    let mut c = Capa::nueva("Pluma", Contenido::Pluma(t), 100., 80., 100, 80);
    c.geo.escala = 1.375;
    let s = Escena::desde(c);
    let b = s.svg().unwrap();
    assert!(b.contains("clipPath"));
    assert!(!b.contains("<image"));
    let reabierta: Escena = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
    let doble = reabierta.render(2.).unwrap();
    assert_eq!((doble.w, doble.h), (200, 160));
    assert_eq!(reabierta.svg().unwrap(), b);
    assert!(doble.rgba.chunks_exact(4).any(|p| p[3] > 0));
}
