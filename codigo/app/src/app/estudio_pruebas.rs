//! Gestos en la interfaz real de eframe. La referencia son rectángulos de coordenadas
//! enteras pintados a mano en RGBA, independientes del renderizador y de sus mediciones.
use super::*;
use egui_kittest::{
    Harness,
    kittest::{NodeT, Queryable},
};
use recrear_estudio::{Estudio, Ref};
use recrear_nucleo::{
    entrada::Imagen,
    nucleo::{Element, Node, Result_},
};
use recrear_texto::editable::EscenaDoc;
use std::sync::Arc;

const W: usize = 200;
const H: usize = 120;
const CAJAS: [[usize; 4]; 3] = [[10, 10, 12, 16], [45, 37, 24, 26], [140, 80, 36, 20]];

fn pixeles(cajas: &[[usize; 4]]) -> Vec<u8> {
    let mut px = vec![255; W * H * 4];
    for &[x, y, w, h] in cajas {
        for j in y..y + h {
            for i in x..x + w {
                let k = (j * W + i) * 4;
                px[k..k + 3].copy_from_slice(&[0x27, 0x57, 0xb8]);
            }
        }
    }
    px
}

fn ventana(ancho: f32, alto: f32, tema: egui::Theme) -> Harness<'static, App> {
    let mut h = Harness::builder()
        .with_size([ancho, alto])
        .with_theme(tema)
        .with_max_steps(100)
        .build_eframe(|cc| {
            let elements = CAJAS
                .into_iter()
                .map(|[x, y, w, h]| {
                    let nodos = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)]
                        .into_iter()
                        .map(|(x, y)| {
                            let (x, y) = (x as f64, y as f64);
                            Node {
                                x,
                                y,
                                ix: x,
                                iy: y,
                                ox: x,
                                oy: y,
                            }
                        })
                        .collect();
                    Element {
                        ink: 0,
                        loops: vec![],
                        paths: vec![nodos],
                        tile: 0,
                        fill: "#2757B8".into(),
                    }
                })
                .collect();
            let base = Arc::new(Result_ {
                w: W,
                h: H,
                background: "#FFFFFF".into(),
                elements,
                inks: vec![],
                order: vec![],
                sigma: 0.0,
                tau: 0.0,
                tintas: 1,
                descartadas: vec![],
                added: 0,
                tol: 0.0,
            });
            let rgba = pixeles(&CAJAS);
            let mut e = Estudio::nuevo(EscenaDoc::de(&base), Arc::new(rgba.clone()), None);
            assert_eq!(e.lienzo.n_malo, 0);
            e.sel = (0..3).map(Ref::P).collect();
            let rec = trabajo::Recreacion {
                svg: vec![],
                pintado: rgba.clone(),
                nota: 100.0,
                nota_formas: 100.0,
                tintas: 1,
                piezas: 3,
                corregidos: 0,
                ms: 0,
                modo: Modo::Exacta,
                motor: Motor::Fiel,
                quedan: 0,
                quedan_svg: 0,
                aviso: None,
                escena: Some(trabajo::Escena::Fiel(base)),
                exacta: None,
            };
            let tex_orig = Some(textura(&cc.egui_ctx, "original", W, H, &rgba));
            let im = Imagen {
                w: W,
                h: H,
                rgba,
                jpeg: false,
                premul: None,
                ori: 1,
            };
            let doc = trabajo::Documento {
                nativa: None,
                muestreo: 1,
                nombre: "formas.png".into(),
                ruta: "formas.png".into(),
                im,
                dpi: 96,
                pagina: 0,
                paginas: 1,
                texto_pdf: None,
                fuentes_pdf: vec![],
            };
            App {
                estudio: Some(e),
                en_estudio: true,
                doc: Some(Arc::new(doc)),
                rec: Some(rec),
                tex_orig,
                ..App::default()
            }
        });
    h.run_steps(5);
    h
}

fn captura(h: &mut Harness<'_, App>, nombre: &str) {
    if let Some(ruta) = std::env::var_os("RECREAR_CAPTURAS_ESTUDIO") {
        std::fs::create_dir_all(&ruta).unwrap();
        h.render()
            .unwrap()
            .save(std::path::PathBuf::from(ruta).join(format!("{nombre}.png")))
            .unwrap();
    }
}

fn pulsar(h: &mut Harness<'_, App>, nombre: &str) {
    h.get_by_label(nombre).click();
    h.run_steps(4);
}

fn comprobar(h: &Harness<'_, App>, cajas: &[[usize; 4]]) {
    let lienzo = &h.state().estudio().unwrap().lienzo;
    let esperados = pixeles(cajas);
    let distintos = esperados
        .chunks_exact(4)
        .zip(pixeles(&CAJAS).chunks_exact(4))
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(lienzo.n_malo, distintos);
    assert_eq!(
        lienzo
            .px
            .chunks_exact(4)
            .zip(esperados.chunks_exact(4))
            .filter(|(a, b)| a != b)
            .count(),
        0
    );
}

#[test]
fn alinear_repartir_y_conservar_lo_aplicado() {
    let mut h = ventana(1280.0, 800.0, egui::Theme::Light);
    comprobar(&h, &CAJAS);
    captura(&mut h, "seleccion");
    pulsar(&mut h, "Alinear arriba");
    let mut cajas = [[10, 10, 12, 16], [45, 10, 24, 26], [140, 10, 36, 20]];
    comprobar(&h, &cajas);
    pulsar(&mut h, "Centros iguales en horizontal");
    cajas[1][0] = 75; // Centros 16, 87 y 158.
    comprobar(&h, &cajas);
    pulsar(&mut h, "Deshacer");
    cajas[1][0] = 45;
    comprobar(&h, &cajas);
    pulsar(&mut h, "Rehacer");
    cajas[1][0] = 75;
    comprobar(&h, &cajas);
    pulsar(&mut h, "Huecos iguales en horizontal");
    cajas[1][0] = 69; // 47 px de separación a cada lado.
    comprobar(&h, &cajas);
    pulsar(&mut h, "Lienzo");
    pulsar(&mut h, "Centrar horizontalmente");
    for b in &mut cajas {
        b[0] += 7;
    }
    comprobar(&h, &cajas);
    captura(&mut h, "distribucion");
    pulsar(&mut h, "Listo");
    assert!(!h.state().en_estudio());
    let diferencias = h.state().distintos();
    assert!(diferencias > 0);
    h.get_by_label(&format!(
        "Vista actual · {} píxeles distintos del original",
        miles(diferencias)
    ));
    assert!(h.query_by_label_contains("Idéntica al original").is_none());
    let guardado = recrear_estudio::svg::svg(h.state().estudio().unwrap());
    pulsar(&mut h, "Estudio");
    pulsar(&mut h, "Alinear abajo");
    assert_ne!(h.state().estudio().unwrap().lienzo.px, pixeles(&cajas));
    pulsar(&mut h, "Cancelar");
    comprobar(&h, &cajas);
    assert_eq!(h.state().pintado_actual(), Some(pixeles(&cajas).as_slice()));
    assert_eq!(h.state().distintos(), diferencias);
    let ruta = std::env::temp_dir().join(format!("recrear-estudio-{}.svg", std::process::id()));
    h.state_mut().exportar_en(Formato::Svg, &ruta).unwrap();
    let svg = std::fs::read_to_string(&ruta).unwrap();
    std::fs::remove_file(&ruta).unwrap();
    assert_eq!(svg, guardado);
    assert_eq!(svg.matches("transform=").count(), 3);
}

#[test]
fn controles_visibles_en_dos_temas_y_cuatro_anchos() {
    for tema in [egui::Theme::Dark, egui::Theme::Light] {
        for ancho in [640.0, 800.0, 1024.0, 1280.0] {
            let mut h = ventana(ancho, 650.0, tema);
            h.state_mut().vista_estudio_mut().leyendo = true;
            h.run_steps(3);
            let pantalla = Rect::from_min_size(Pos2::ZERO, egui::vec2(ancho, 650.0));
            for nombre in [
                "Cancelar",
                "Deshacer",
                "Rehacer",
                "Buscar",
                "Listo",
                "Alinear a la izquierda",
                "Alinear abajo",
                "Centros iguales en vertical",
                "Leyendo el texto…",
                "Lienzo del Estudio",
            ] {
                let r = h.get_by_label(nombre).rect();
                assert!(
                    pantalla.contains_rect(r),
                    "{nombre} fuera de {pantalla:?} en {r:?}"
                );
            }
            assert!(h.state().vista_estudio().lienzo().width() > ancho * 0.5);
            h.check_accessibility();
            pulsar(&mut h, "Buscar");
            for nombre in [
                "Texto que buscar",
                "Texto de reemplazo",
                "Cambiar todos",
                "×",
            ] {
                let r = h.get_by_label(nombre).rect();
                assert!(
                    pantalla.contains_rect(r),
                    "{nombre} fuera de {pantalla:?} en {r:?}"
                );
            }
            h.check_accessibility();
            if ancho == 640.0 {
                captura(&mut h, &format!("compacto-{tema:?}"));
            }
            h.key_press(egui::Key::Escape);
            h.run_steps(3);
            assert!(h.state().vista_estudio().buscar.is_none());
            assert_eq!(h.state().estudio().unwrap().sel.len(), 3);
            pulsar(&mut h, "Listo");
            for nombre in ["Estudio", "Exportar", "Editar texto"] {
                let r = h.get_by_label(nombre).rect();
                assert!(
                    pantalla.contains_rect(r),
                    "{nombre} fuera de {pantalla:?} en {r:?}"
                );
            }
        }
    }
}

#[test]
fn una_zona_cuenta_como_un_bloque_y_dos_no_se_reparten() {
    let mut h = ventana(1024.0, 680.0, egui::Theme::Dark);
    let e = h.state_mut().estudio_mut().unwrap();
    for i in 0..2 {
        e.sc.piezas[i].fondo = Some("zona:1".into());
    }
    h.run_steps(3);
    h.get_by_label("2 elementos");
    for nombre in [
        "Huecos iguales en horizontal",
        "Centros iguales en vertical",
    ] {
        assert!(h.get_by_label(nombre).accesskit_node().is_disabled());
    }
    h.state_mut().estudio_mut().unwrap().sel.pop();
    h.run_steps(3);
    h.get_by_label("Zona de relleno");
    assert!(h.query_by_label("Repartir").is_none());
    pulsar(&mut h, "Alinear a la derecha");
    comprobar(
        &h,
        &[[141, 10, 12, 16], [176, 37, 24, 26], [140, 80, 36, 20]],
    );
}

#[test]
fn arrastre_rapido_y_cancelacion_no_desplazan_el_origen() {
    let mut h = ventana(1280.0, 800.0, egui::Theme::Light);
    h.state_mut().estudio_mut().unwrap().sel = vec![Ref::P(0)];
    h.run_steps(3);
    h.state_mut().vista_estudio_mut().k = 4.0;
    h.state_mut().vista_estudio_mut().vb = (0.0, 0.0);
    let vista = h.state().vista_estudio();
    let a = vista.a_pantalla(15.0, 15.0);
    let b = vista.a_pantalla(45.0, 25.0);
    // El primer evento de movimiento termina ya fuera de la pequeña pieza pulsada.
    for cancelar in [true, false] {
        h.hover_at(a);
        h.step();
        h.drag_at(a);
        h.step();
        h.hover_at(b);
        h.step();
        let mut movidas = CAJAS;
        movidas[0] = [40, 20, 12, 16];
        comprobar(&h, &movidas);
        if cancelar {
            h.key_press(egui::Key::Escape);
            h.step();
        }
        h.drop_at(b);
        h.run_steps(3);
        comprobar(&h, if cancelar { &CAJAS } else { &movidas });
        assert_eq!(
            h.state().estudio().unwrap().hist.len(),
            usize::from(!cancelar)
        );
    }
}

#[test]
fn el_cursor_sigue_la_edicion_y_buscar_no_escribe_en_el_lienzo() {
    use recrear_texto::fuentes::{Catalogo, Familia};
    let mut h = ventana(1024.0, 720.0, egui::Theme::Light);
    let e = h.state_mut().estudio_mut().unwrap();
    let inter = Familia::de_bytes(
        "Inter",
        400,
        false,
        include_bytes!("../../fuentes/Inter-Regular.otf"),
    )
    .unwrap();
    e.cat = Some(Arc::new(Catalogo {
        familias: vec![Arc::new(inter)],
    }));
    let i = e.texto_nuevo(30.0, 66.0).unwrap();
    e.escribir("Año 2025");
    let fin = e.cursor_texto().unwrap();
    h.run_steps(3);
    h.key_press(egui::Key::ArrowLeft);
    h.run_steps(3);
    let e = h.state().estudio().unwrap();
    let ahora = e.cursor_texto().unwrap();
    assert!(ahora[0] < fin[0]);
    assert_eq!(
        e.letra_en(i, (ahora[0], (ahora[1] + ahora[3]) * 0.5)),
        Some(7)
    );
    h.key_press(egui::Key::Delete);
    h.step();
    h.input_mut().events.push(egui::Event::Text("6".into()));
    h.run_steps(3);
    assert_eq!(h.state().estudio().unwrap().sc.cajas[i].plain(), "Año 2026");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::F);
    h.run_steps(4);
    assert!(h.state().estudio().unwrap().tx.is_none());
    h.input_mut().events.push(egui::Event::Text("2026".into()));
    h.run_steps(3);
    assert_eq!(h.state().vista_estudio().buscar.as_ref().unwrap().q, "2026");
    assert_eq!(h.state().estudio().unwrap().sc.cajas[i].plain(), "Año 2026");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(h.state().vista_estudio().buscar.is_none());
    assert_eq!(h.state().estudio().unwrap().sel, [Ref::C(i)]);
    pulsar(&mut h, "Contenido del texto");
    h.key_press(egui::Key::End);
    h.run_steps(2);
    h.input_mut().events.push(egui::Event::Text(" RD".into()));
    h.run_steps(2);
    pulsar(&mut h, "Listo");
    assert_eq!(
        h.state().estudio().unwrap().sc.cajas[i].plain(),
        "Año 2026 RD"
    );
}

#[test]
fn identificar_con_seleccion_usa_solo_el_original_al_confirmar() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static CONSULTAS: AtomicUsize = AtomicUsize::new(0);
    let mut h = ventana(1120.0, 780.0, egui::Theme::Light);
    h.state_mut().vista_estudio_mut().fuentes_pdf = vec!["Inter".into(), "Inter Bold".into()];
    h.state_mut().estudio_mut().unwrap().color("#FF0000");
    h.run_steps(3);
    pulsar(&mut h, "Identificar fuente");
    h.state_mut()
        .vista_estudio_mut()
        .sustituir_consulta(false, |clave, png| {
            CONSULTAS.fetch_add(1, Ordering::SeqCst);
            assert_eq!(clave, "solo-para-pruebas");
            let muestra = image::load_from_memory(png).unwrap().to_rgba8();
            assert_eq!(muestra.dimensions(), (184, 108));
            let original = pixeles(&CAJAS);
            for (x, y, px) in muestra.enumerate_pixels() {
                let k = ((y as usize + 1) * W + x as usize + 1) * 4;
                assert_eq!(px.0, original[k..k + 4]);
            }
            Ok(vec![crate::identificar::Candidata {
                nombre: "Familia de prueba".into(),
                url: "https://www.whatfontis.com/Prueba.font".into(),
                licencia: "Comercial".into(),
                sitio: "Catálogo de prueba".into(),
            }])
        });
    h.run_steps(3);
    h.get_by_label("Fuentes declaradas en esta página (2)");
    h.get_by_label("WhatTheFont");
    h.get_by_label("WhatFontIs");
    h.get_by_label("Guardar PNG");
    h.get_by_label("Copiar imagen");
    h.get_by_label("Recorte original · 184 × 108 px");
    captura(&mut h, "identificar");
    h.key_press(egui::Key::Delete);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::S);
    h.run_steps(3);
    assert!(h.state().en_estudio() && h.state().vista_estudio().identificando());
    assert_eq!(h.state().estudio().unwrap().sel.len(), 3);
    pulsar(&mut h, "Clave de API de WhatFontIs");
    h.input_mut()
        .events
        .push(egui::Event::Text("reemplazar".into()));
    h.run_steps(3);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(2);
    h.input_mut().events.push(egui::Event::Paste("  solo-para-pruebas\r\n".into()));
    h.run_steps(3);
    h.input_mut().events.push(egui::Event::Paste("una\notra".into()));
    h.run_steps(3);
    h.get_by_label("Pega una sola línea de texto con la clave.");
    h.get_by_label("Pegar");
    assert_eq!(h.state().estudio().unwrap().sel.len(), 3);
    assert!(h.query_all_by_value("solo-para-pruebas").next().is_none());
    assert_eq!(CONSULTAS.load(Ordering::SeqCst), 0);
    pulsar(&mut h, "Enviar recorte a WhatFontIs");
    let t = std::time::Instant::now();
    while h.query_by_label("Sugerencias de WhatFontIs").is_none() {
        assert!(
            t.elapsed().as_secs() < 3,
            "sin respuesta del simulador local"
        );
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    h.get_by_label("Familia de prueba");
    h.get_by_label("Catálogo de prueba · Comercial");
    assert_eq!(CONSULTAS.load(Ordering::SeqCst), 1);
    pulsar(&mut h, "Cerrar");
    assert!(!h.state().vista_estudio().identificando());
    assert_eq!(h.state().estudio().unwrap().sel.len(), 3);
}

#[test]
fn modo_local_deja_recortar_y_oculta_enlaces_y_clave() {
    let mut h = ventana(880.0, 640.0, egui::Theme::Light);
    pulsar(&mut h, "Identificar fuente");
    h.state_mut()
        .vista_estudio_mut()
        .sustituir_consulta(true, |_, _| panic!("consulta inesperada"));
    h.run_steps(4);
    h.get_by_label("Modo local");
    for control in [
        "WhatTheFont",
        "WhatFontIs",
        "Enviar recorte a WhatFontIs",
        "Clave de API de WhatFontIs",
    ] {
        assert!(h.query_by_label(control).is_none(), "{control}");
    }
    h.get_by_label("Guardar PNG");
    pulsar(&mut h, "Copiar imagen");
    h.get_by_label("Recorte copiado al portapapeles.");
    pulsar(&mut h, "Ajustar recorte");
    h.get_by_label("Original para recortar");
}

#[test]
fn recorte_manual_sin_ocr_no_edita_el_documento() {
    let mut h = ventana(800.0, 680.0, egui::Theme::Dark);
    h.state_mut().estudio_mut().unwrap().sel.clear();
    h.run_steps(3);
    pulsar(&mut h, "Identificar fuente");
    h.run_steps(5);
    let r = h.get_by_label("Original para recortar").rect();
    let a = r.min + r.size() * 0.75;
    let b = r.min + r.size() * 0.25;
    h.hover_at(a);
    h.step();
    h.drag_at(a);
    h.step();
    h.hover_at(b);
    h.step();
    h.drop_at(b);
    h.run_steps(3);
    captura(&mut h, "recortar");
    pulsar(&mut h, "Ver recorte");
    h.get_by_label_contains("Recorte original ·");
    h.get_by_label("Ajustar recorte");
    assert!(h.state().vista_estudio().identificando());
    h.key_press(egui::Key::Escape);
    h.run_steps(4);
    assert!(!h.state().vista_estudio().identificando());
    assert!(!h.state().estudio().unwrap().hay_cambios());
    comprobar(&h, &CAJAS);
}

#[test]
fn lupa_compara_los_pixeles_y_conserva_el_punto_al_editar() {
    for (ancho, alto, tema) in [
        (640.0, 650.0, egui::Theme::Dark),
        (1152.0, 800.0, egui::Theme::Light),
    ] {
        let mut h = ventana(ancho, alto, tema);
        h.key_press(egui::Key::L);
        h.run_steps(4);
        let a = h.state().vista_estudio().a_pantalla(12.5, 14.5);
        let b = h.state().vista_estudio().a_pantalla(26.5, 24.5);
        h.hover_at(a);
        h.run_steps(3);
        h.get_by_label("X 12   Y 14");
        assert_eq!(h.query_all_by_label("RGBA  39  87  184  255").count(), 2);
        h.get_by_label("RGBA  0  0  0  0");
        h.key_press(egui::Key::F);
        h.run_steps(3);
        h.hover_at(b);
        h.run_steps(3);
        h.get_by_label("X 12   Y 14");
        h.get_by_label("Seguir cursor");
        h.state_mut().estudio_mut().unwrap().color("#FF0000");
        h.run_steps(3);
        h.get_by_label("RGBA  39  87  184  255");
        h.get_by_label("RGBA  255  0  0  255");
        h.get_by_label("RGBA  216  87  184  0");
        let pantalla = Rect::from_min_size(Pos2::ZERO, egui::vec2(ancho, alto));
        for z in [4, 8, 16] {
            pulsar(&mut h, &format!("{z}×"));
            h.check_accessibility();
            for nombre in [
                "Lupa · Original",
                "Lupa · Edición",
                "Lupa · Diferencia absoluta",
            ] {
                let r = h.get_by_label(nombre).rect();
                assert!(
                    pantalla.contains_rect(r),
                    "{nombre} fuera de {pantalla:?} en {r:?}"
                );
                assert_eq!(r.width() as usize % (2 * z), z);
                assert_eq!(r.height() as usize % (2 * z), z);
            }
            if z == 8 {
                captura(&mut h, &format!("lupa-{tema:?}"));
            }
            if std::env::var_os("RECREAR_CAPTURAS_ESTUDIO").is_some() {
                let im = h.render().unwrap();
                // Entre los píxeles x=9 y x=10 hay una frontera recta; no se deben mezclar los colores.
                for (nombre, exterior, interior) in [
                    ("Lupa · Original", [255, 255, 255, 255], [39, 87, 184, 255]),
                    ("Lupa · Edición", [255, 255, 255, 255], [255, 0, 0, 255]),
                    (
                        "Lupa · Diferencia absoluta",
                        [24, 33, 46, 255],
                        [255, 132, 46, 255],
                    ),
                ] {
                    let c = h.get_by_label(nombre).rect().center();
                    let fin = (c.x - 2.5 * z as f32).round() as u32;
                    for col in fin - z as u32..fin + z as u32 {
                        assert_eq!(
                            im.get_pixel(col, c.y.round() as u32).0,
                            if col < fin { exterior } else { interior },
                            "{nombre}, zoom {z}, columna {col}, frontera en {fin}"
                        );
                    }
                }
            }
        }
        pulsar(&mut h, "Seguir cursor");
        h.hover_at(b);
        h.run_steps(3);
        h.get_by_label("X 26   Y 24");
        h.get_by_label("RGBA  0  0  0  0");
        pulsar(&mut h, "Lupa");
        assert!(h.query_by_label("Lupa · Original").is_none());
        assert_eq!(h.state().estudio().unwrap().hist.len(), 1);
    }
}

fn esperar_etiqueta(h: &mut Harness<'_, App>, patron: &str) {
    let t = std::time::Instant::now();
    while h.query_all_by_label_contains(patron).next().is_none() {
        if t.elapsed().as_secs() >= 15 {
            h.get_by_label_contains(patron);
            break;
        }
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    h.run_steps(3);
}

#[test]
fn contraste_local_sin_catalogo_activo_permanece_en_el_estudio() {
    let mut h = ventana(1080.0, 800.0, egui::Theme::Light);
    assert!(h.state().estudio().unwrap().cat.is_none());
    pulsar(&mut h, "Identificar fuente");
    pulsar(&mut h, "Comparar con fuentes locales");
    pulsar(&mut h, "Texto exacto del recorte");
    h.input_mut()
        .events
        .push(egui::Event::Text("a".repeat(161)));
    h.run_steps(3);
    pulsar(&mut h, "Medir ajuste local");
    esperar_etiqueta(&mut h, "hasta 160 caracteres");
    assert!(h.query_by_label("Aplicar").is_none());
    pulsar(&mut h, "Cerrar");
    comprobar(&h, &CAJAS);
}

#[test]
fn contraste_local_cruza_dos_lineas_y_aplica_una_fuente_deshacible() {
    use recrear_texto::fuentes::{Catalogo, Familia};
    let mut h = ventana(1160.0, 880.0, egui::Theme::Light);
    let inter = Familia::de_bytes(
        "Inter",
        400,
        false,
        include_bytes!("../../fuentes/Inter-Regular.otf"),
    )
    .unwrap();
    let cat = Arc::new(Catalogo {
        familias: vec![Arc::new(inter)],
    });
    let mut sc = h.state().estudio().unwrap().sc.clone();
    sc.piezas.clear();
    let mut e = Estudio::nuevo(sc, Arc::new(vec![255; W * H * 4]), Some(cat.clone()));
    for (y, t) in [(15.0, "Factura"), (68.0, "2026 Norte")] {
        let i = e.texto_nuevo(18.0, y).unwrap();
        e.escribir(t);
        e.terminar_texto();
        e.estilo(&recrear_estudio::Estilo {
            size: Some(26.0),
            ..Default::default()
        });
        e.sc.cajas[i].doc_text = vec![t.into()];
    }
    let original = e.pintar_todo();
    let mut e = Estudio::nuevo(e.sc, Arc::new(original), Some(cat));
    e.sel = vec![Ref::C(0)];
    e.estilo(&recrear_estudio::Estilo {
        wt: Some(700),
        ..Default::default()
    });
    h.state_mut().estudio = Some(e);
    h.run_steps(4);
    pulsar(&mut h, "Identificar fuente");
    h.get_by_label("Lectura original · 6 letras distintas · 0 cifras");
    pulsar(&mut h, "Comparar con fuentes locales");
    pulsar(&mut h, "Medir ajuste local");
    esperar_etiqueta(&mut h, "finalista");
    h.get_by_label("Inter 400");
    pulsar(&mut h, "Contrastar con otra línea del mismo estilo");
    let r = h.get_by_label("Original para recortar").rect();
    let punto =
        |x: f32, y: f32| r.min + egui::vec2(x / W as f32 * r.width(), y / H as f32 * r.height());
    let a = punto(13., 62.);
    let b = punto(165., 103.);
    h.hover_at(a);
    h.step();
    h.drag_at(a);
    h.step();
    h.hover_at(b);
    h.step();
    h.drop_at(b);
    h.run_steps(4);
    pulsar(&mut h, "Ver recorte");
    pulsar(&mut h, "Texto exacto del recorte");
    h.input_mut()
        .events
        .push(egui::Event::Text("2026 Norte".into()));
    h.run_steps(3);
    pulsar(&mut h, "Medir ajuste local");
    esperar_etiqueta(&mut h, "2 muestra");
    h.get_by_label("Inter 400");
    pulsar(&mut h, "Aplicar también tamaño y espaciado");
    captura(&mut h, "contraste-local");
    pulsar(&mut h, "Aplicar");
    assert!(!h.state().vista_estudio().identificando());
    let aplicada = &h.state().estudio().unwrap().sc.cajas[0];
    assert_eq!(aplicada.wt, 400);
    assert!((aplicada.size - 26.).abs() < 0.5);
    assert!((aplicada.tracking * aplicada.size / 1000.).abs() < 0.2);
    assert_eq!(aplicada.esc, 1.0);
    pulsar(&mut h, "Deshacer");
    let anterior = &h.state().estudio().unwrap().sc.cajas[0];
    assert_eq!(anterior.wt, 700);
    assert_eq!(anterior.size, 26.);
    assert_eq!(anterior.tracking, 0.);
}

#[test]
fn edicion_directa_en_copia_mantiene_original_y_compara() {
    let mut h = Harness::builder().with_size([1150., 820.]).with_max_steps(100).build_eframe(|cc| {
        let datos = include_bytes!("../../comprobar/documento.pdf");
        let d = trabajo::abrir_bytes_nivel("prueba.pdf", datos, 0, 1).unwrap();
        let tex = textura(&cc.egui_ctx, "página", d.im.w, d.im.h, &d.im.rgba);
        App { doc: Some(Arc::new(d)), tex_orig: Some(tex), ..App::default() }
    });
    h.run_steps(4);
    pulsar(&mut h, "Editar original en copia");
    esperar_etiqueta(&mut h, "Contenido del tramo");
    pulsar(&mut h, "Contenido del tramo");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.run_steps(2);
    h.input_mut().events.push(egui::Event::Text("Muestra".into()));
    h.run_steps(3);
    pulsar(&mut h, "Comprobar cambios");
    esperar_etiqueta(&mut h, "Guardar copia editada");
    pulsar(&mut h, "Diferencias");
    h.get_by_label_contains("píxeles distintos en la página");
    pulsar(&mut h, "Restaurar objeto");
    assert!(h.query_by_label("Guardar copia editada").is_none());
    pulsar(&mut h, "Volver al original");
    assert!(h.state().directo.is_none());
    assert!(h.state().rec.is_none());
    assert_eq!(h.state().doc.as_ref().unwrap().nativa.as_ref().unwrap().original(), include_bytes!("../../comprobar/documento.pdf"));
}
