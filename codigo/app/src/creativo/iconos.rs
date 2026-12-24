//! Iconos de la interfaz. El dibujo usa unidades lógicas para respetar los PPP.
use egui::{Button, Color32, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, vec2};

fn violeta(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::from_rgb(177, 166, 255)
    } else {
        Color32::from_rgb(83, 69, 204)
    }
}

pub(crate) fn marca(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(24., 24.), Sense::hover());
    let pt = |x: f32, y: f32| r.min + vec2(x, y);
    let p = ui.painter();
    let tinta = violeta(ui);
    let bloque = |x: f32, y: f32, w: f32, h: f32| {
        p.rect_filled(Rect::from_min_size(pt(x, y), vec2(w, h)), 0., tinta);
    };
    bloque(2., 2., 4.6, 20.);
    bloque(6.5, 2., 7.5, 4.6);
    bloque(8.2, 10.8, 5.8, 4.6);
    let curva = (0..=24)
        .map(|i| {
            let a = std::f32::consts::PI * (i as f32 / 24. - 0.5);
            pt(14. + 4.4 * a.cos(), 8.7 + 4.4 * a.sin())
        })
        .collect();
    p.add(Shape::line(curva, Stroke::new(4.6, tinta)));
    p.add(Shape::convex_polygon(
        vec![pt(10., 17.), pt(17., 17.), pt(22., 22.), pt(15., 22.)],
        tinta,
        Stroke::NONE,
    ));
}

pub(super) fn boton(
    ui: &mut Ui,
    nombre: &str,
    ayuda: &str,
    seleccionado: bool,
    habilitado: bool,
) -> bool {
    let r = ui
        .add_enabled(
            habilitado,
            Button::new("")
                .selected(seleccionado)
                .min_size(vec2(32., 32.))
                .frame(false),
        )
        .accessible_name(ayuda)
        .on_hover_text(ayuda)
        .on_disabled_hover_text(ayuda);
    let dark = ui.visuals().dark_mode;
    let activo = habilitado && ui.is_enabled();
    let color = if !activo {
        ui.visuals().text_color().gamma_multiply(0.38)
    } else if seleccionado {
        violeta(ui)
    } else {
        ui.visuals().text_color()
    };
    let fondo = if seleccionado {
        if dark {
            Color32::from_rgb(54, 47, 86)
        } else {
            Color32::from_rgb(237, 234, 255)
        }
    } else if activo && (r.hovered() || r.is_pointer_button_down_on()) {
        color.gamma_multiply(if r.is_pointer_button_down_on() {
            0.16
        } else {
            0.08
        })
    } else {
        Color32::TRANSPARENT
    };
    let zona = Rect::from_center_size(r.rect.center(), vec2(32., 32.));
    ui.painter().rect_filled(zona, 7., fondo);
    if r.has_focus() {
        ui.painter()
            .rect_stroke(zona, 7., Stroke::new(1.5, violeta(ui)), StrokeKind::Inside);
    }
    dibujo(ui, nombre, zona.center(), color);
    r.clicked()
}

pub(super) fn dibujo(ui: &Ui, nombre: &str, centro: Pos2, color: Color32) {
    let p = ui.painter();
    let pt = |x: f32, y: f32| centro + vec2(x - 12., y - 12.) * 0.83;
    let trazo = Stroke::new(1.5, color);
    let linea = |v: &[(f32, f32)]| {
        p.add(Shape::line(
            v.iter().map(|&(x, y)| pt(x, y)).collect(),
            trazo,
        ));
    };
    let circulo = |x: f32, y: f32, r: f32| {
        p.circle_stroke(pt(x, y), r * 0.83, trazo);
    };
    let caja = |x: f32, y: f32, w: f32, h: f32, radio: u8| {
        p.rect_stroke(
            Rect::from_min_max(pt(x, y), pt(x + w, y + h)),
            radio,
            trazo,
            StrokeKind::Middle,
        );
    };
    let curva = |a: (f32, f32), b: (f32, f32), c: (f32, f32), d: (f32, f32)| {
        let puntos = (0..=14)
            .map(|i| {
                let t = i as f32 / 14.;
                let u = 1. - t;
                let x = |a: f32, b: f32, c: f32, d: f32| {
                    u * u * u * a + 3. * u * u * t * b + 3. * u * t * t * c + t * t * t * d
                };
                pt(x(a.0, b.0, c.0, d.0), x(a.1, b.1, c.1, d.1))
            })
            .collect();
        p.add(Shape::line(puntos, trazo));
    };
    match nombre {
        "mas" | "acercar" | "alejar" => {
            linea(&[(4., 12.), (20., 12.)]);
            if nombre != "alejar" {
                linea(&[(12., 4.), (12., 20.)]);
            }
        }
        "arriba" => linea(&[(6., 15.), (12., 9.), (18., 15.)]),
        "abajo" => linea(&[(6., 9.), (12., 15.), (18., 9.)]),
        "buscar" => {
            circulo(10.5, 10.5, 7.2);
            linea(&[(15.7, 15.7), (21., 21.)]);
        }
        "texto" => {
            linea(&[(4., 8.), (4., 4.), (20., 4.), (20., 8.)]);
            linea(&[(12., 4.), (12., 20.)]);
            linea(&[(8., 20.), (16., 20.)]);
        }
        "puntero" => linea(&[(3., 3.), (10., 21.), (13., 13.), (21., 10.), (3., 3.)]),
        "pluma" => {
            linea(&[
                (3., 3.),
                (16., 7.),
                (18., 14.),
                (14., 18.),
                (7., 16.),
                (3., 3.),
                (10., 10.),
            ]);
            circulo(11.5, 11.5, 2.);
            linea(&[(13., 19.), (19., 13.), (22., 16.), (16., 22.), (13., 19.)]);
        }
        "curva" => {
            let puntos = (0..=120)
                .map(|i| {
                    let a = i as f32 * std::f32::consts::PI / 120.;
                    let r = 10.2 * (5. * a).cos();
                    pt(12. + r * a.sin(), 12. - r * a.cos())
                })
                .collect();
            p.add(Shape::line(puntos, trazo));
        }
        "forma" => {
            linea(&[(12., 2.), (6.8, 10.), (17.2, 10.), (12., 2.)]);
            circulo(6.3, 17.25, 4.1);
            caja(13.6, 13.4, 7.8, 7.8, 1);
        }
        "trama" => {
            for y in 0..3 {
                for x in 0..3 {
                    p.circle_filled(
                        pt(4.5 + x as f32 * 7.5, 4.5 + y as f32 * 7.5),
                        1. + (x + y) as f32 * 0.33,
                        color,
                    );
                }
            }
        }
        "imagen" => {
            caja(2.5, 3.5, 19., 17., 2);
            circulo(8., 9., 1.7);
            linea(&[(4., 20.), (10., 14.), (12., 16.), (17., 11.), (21., 15.)]);
        }
        "pincel" => {
            curva((9., 13.), (14., 6.), (20., 1.), (21.2, 2.8));
            curva((21.2, 2.8), (23., 4.5), (17., 11.), (11.5, 15.8));
            curva((11.5, 15.8), (12.7, 20.5), (6., 22.), (2., 20.8));
            curva((2., 20.8), (6.6, 19.4), (2.7, 12.4), (9., 13.));
            linea(&[(9., 13.), (11.5, 15.8)]);
        }
        "ajustes" => {
            for (x, y) in [(8., 5.), (16., 12.), (9., 19.)] {
                linea(&[(2.5, y), (x - 2.1, y)]);
                circulo(x, y, 2.1);
                linea(&[(x + 2.1, y), (21.5, y)]);
            }
        }
        "mano" => {
            linea(&[(6., 13.), (6., 6.)]);
            curva((6., 6.), (6., 3.5), (9.5, 3.5), (9.5, 6.));
            linea(&[(9.5, 10.), (9.5, 3.8)]);
            curva((9.5, 3.8), (9.5, 1.2), (13.1, 1.2), (13.1, 3.8));
            linea(&[(13.1, 3.8), (13.1, 10.)]);
            curva((13.1, 5.5), (13.1, 2.8), (16.6, 2.8), (16.6, 5.5));
            linea(&[(16.6, 5.5), (16.6, 11.)]);
            curva((16.6, 8.), (16.6, 5.3), (20., 5.3), (20., 8.));
            linea(&[(20., 8.), (20., 14.5)]);
            curva((20., 14.5), (20., 23.), (10.5, 24.), (7., 19.5));
            linea(&[(7., 19.5), (2.1, 13.)]);
            curva((2.1, 13.), (1., 11.5), (3.3, 9.3), (6., 13.));
        }
        "capas" => {
            linea(&[(2., 7.5), (12., 2.5), (22., 7.5), (12., 12.5), (2., 7.5)]);
            for y in [12., 16.5] {
                linea(&[(2., y), (12., y + 5.), (22., y)]);
            }
        }
        "ojo" => {
            curva((1.7, 12.), (6.4, 3.), (17.6, 3.), (22.3, 12.));
            curva((1.7, 12.), (6.4, 21.), (17.6, 21.), (22.3, 12.));
            circulo(12., 12., 3.15);
        }
        "oculto" => {
            linea(&[(2.5, 2.5), (21.5, 21.5)]);
            curva((2., 12.), (2.8, 10.), (4., 8.5), (6.1, 7.1));
            curva((2., 12.), (4.7, 17.7), (10.5, 20.1), (15.5, 18.1));
            curva((9.6, 5.6), (14., 4.5), (19.4, 6.4), (22., 12.));
            linea(&[(22., 12.), (19.6, 15.2)]);
        }
        "fijo" | "libre" => {
            caja(4., 10.5, 16., 10.8, 2);
            let k = if nombre == "fijo" { 0. } else { 2.9 };
            curva((7., 7.), (7., 0.9), (17., 0.9), (17., 7.));
            linea(&[(7., 7.), (7., 10.5)]);
            linea(&[(17., 7.), (17., 10.5 - k)]);
            linea(&[(12., 14.4), (12., 17.3)]);
        }
        "copiar" => {
            caja(8.2, 8.2, 13.3, 13.3, 2);
            linea(&[
                (5., 15.8),
                (4., 15.8),
                (2.5, 14.4),
                (2.5, 4.),
                (4., 2.5),
                (14.4, 2.5),
                (15.8, 4.),
                (15.8, 5.),
            ]);
        }
        "quitar" => {
            linea(&[(3., 6.), (21., 6.)]);
            linea(&[(8., 5.9), (8.6, 2.6), (15.4, 2.6), (16., 5.9)]);
            linea(&[
                (5.2, 6.),
                (6.1, 20.),
                (7.4, 21.4),
                (16.6, 21.4),
                (17.9, 20.),
                (18.8, 6.),
            ]);
            for x in [10., 14.] {
                linea(&[(x, 10.), (x, 17.)]);
            }
        }
        "deshacer" | "rehacer" => {
            let x = |a| if nombre == "deshacer" { a } else { 24. - a };
            linea(&[(x(8.), 4.), (x(3.), 9.), (x(8.), 14.)]);
            linea(&[(x(3.), 9.), (x(15.), 9.)]);
            curva((x(15.), 9.), (x(23.), 9.), (x(23.), 20.), (x(15.), 20.));
            linea(&[(x(15.), 20.), (x(10.), 20.)]);
        }
        "guardar" => {
            linea(&[
                (4., 3.),
                (16., 3.),
                (21., 8.),
                (21., 20.),
                (20., 21.),
                (4., 21.),
                (3., 20.),
                (3., 4.),
                (4., 3.),
            ]);
            linea(&[(8., 3.), (8., 8.), (15., 8.), (15., 3.)]);
            linea(&[(7., 21.), (7., 13.), (17., 13.), (17., 21.)]);
        }
        "opciones" => {
            circulo(12., 12., 3.1);
            let puntos = (0..8)
                .flat_map(|i| {
                    [(0., 8.), (0.2, 8.), (0.31, 10.1), (0.65, 10.1), (0.76, 8.)].map(
                        move |(d, r)| {
                            let (s, c) = ((i as f32 + d) * std::f32::consts::FRAC_PI_4).sin_cos();
                            pt(12. + r * s, 12. + r * c)
                        },
                    )
                })
                .collect();
            p.add(Shape::closed_line(puntos, trazo));
        }
        "foco" => {
            for (x, y) in [(-1., -1.), (1., 1.), (-1., 1.), (1., -1.)] {
                linea(&[
                    (12. + x * 3., 12. + y * 9.),
                    (12. + x * 9., 12. + y * 9.),
                    (12. + x * 9., 12. + y * 3.),
                ]);
            }
        }
        "abrir" => {
            linea(&[
                (2., 19.7),
                (2., 5.),
                (3., 4.),
                (9., 4.),
                (11.5, 7.),
                (19., 7.),
                (19., 10.3),
            ]);
            linea(&[
                (2., 19.7),
                (5.2, 10.3),
                (22., 10.3),
                (18.8, 19.7),
                (2., 19.7),
            ]);
        }
        "documento" => {
            linea(&[
                (5., 2.),
                (14., 2.),
                (20., 8.),
                (20., 22.),
                (5., 22.),
                (5., 2.),
            ]);
            linea(&[(14., 2.), (14., 8.), (20., 8.)]);
            linea(&[(9., 15.), (16., 15.)]);
            linea(&[(12.5, 11.5), (12.5, 18.5)]);
        }
        "comparar" => {
            caja(2., 3., 20., 18., 2);
            linea(&[(12., 3.), (12., 21.)]);
        }
        "exportar" => {
            linea(&[(3., 14.), (3., 20.), (21., 20.), (21., 14.)]);
            linea(&[(12., 3.), (12., 15.)]);
            linea(&[(6., 9.), (12., 3.), (18., 9.)]);
        }
        _ => {
            for x in [5., 12., 19.] {
                p.circle_filled(pt(x, 12.), 1.4, color);
            }
        }
    }
}
