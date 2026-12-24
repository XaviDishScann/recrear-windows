//! Pluma de curvas cúbicas. Cada ancla mantiene dos mandos independientes.
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Nodo {
    pub p: [f32; 2],
    pub entra: [f32; 2],
    pub sale: [f32; 2],
    pub unido: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Trazo {
    pub nodos: Vec<Nodo>,
    pub cerrar: bool,
    pub relleno: bool,
    pub tinta: [u8; 3],
    pub color: [u8; 3],
    pub ancho: f32,
}
impl Default for Trazo {
    fn default() -> Self {
        Self {
            nodos: vec![],
            cerrar: false,
            relleno: false,
            tinta: [38, 95, 135],
            color: [224, 151, 91],
            ancho: 4.,
        }
    }
}
impl Trazo {
    pub fn validar(&self) -> bool {
        (0.0..=1024.0).contains(&self.ancho)
            && self.nodos.len() <= 6000
            && self.nodos.iter().all(|n| {
                [n.p, n.entra, n.sale]
                    .iter()
                    .flatten()
                    .all(|v| v.abs() <= 1e6)
            })
    }
    pub fn agregar(&mut self, p: [f32; 2]) {
        if self.nodos.len() < 6000 {
            self.nodos.push(Nodo {
                p,
                entra: p,
                sale: p,
                unido: true,
            });
        }
    }
    pub fn mover(&mut self, i: usize, parte: usize, p: [f32; 2]) {
        let Some(n) = self.nodos.get_mut(i) else {
            return;
        };
        for k in 0..2 {
            match parte {
                0 => {
                    let d = p[k] - n.p[k];
                    n.p[k] = p[k];
                    n.entra[k] += d;
                    n.sale[k] += d;
                }
                1 => {
                    n.entra[k] = p[k];
                    if n.unido {
                        n.sale[k] = 2. * n.p[k] - p[k];
                    }
                }
                _ => {
                    n.sale[k] = p[k];
                    if n.unido {
                        n.entra[k] = 2. * n.p[k] - p[k];
                    }
                }
            }
        }
    }
    pub fn suavizar(&mut self, i: usize) {
        let n = self.nodos.len();
        if i >= n || n < 2 {
            return;
        }
        let p = self.nodos[i].p;
        let a = if i == 0 && !self.cerrar {
            p
        } else {
            self.nodos[(i + n - 1) % n].p
        };
        let b = if i + 1 == n && !self.cerrar {
            p
        } else {
            self.nodos[(i + 1) % n].p
        };
        self.nodos[i].unido = true;
        self.mover(i, 2, [p[0] + (b[0] - a[0]) / 6., p[1] + (b[1] - a[1]) / 6.]);
    }
    pub fn svg(&self) -> String {
        if self.nodos.len() < 2 {
            return String::new();
        }
        let mut d = format!("M{} {}", self.nodos[0].p[0], self.nodos[0].p[1]);
        for i in 1..self.nodos.len() + usize::from(self.cerrar) {
            let a = &self.nodos[i - 1];
            let b = &self.nodos[i % self.nodos.len()];
            let _ = write!(
                &mut d,
                " C{} {} {} {} {} {}",
                a.sale[0], a.sale[1], b.entra[0], b.entra[1], b.p[0], b.p[1]
            );
        }
        if self.cerrar {
            d.push_str(" Z");
        }
        let pintar = |c: [u8; 3]| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2]);
        let fondo = if self.relleno {
            pintar(self.color)
        } else {
            "none".into()
        };
        format!(
            r#"<path d="{d}" fill="{fondo}" stroke="{}" stroke-width="{}" stroke-linejoin="round" stroke-linecap="round"/>"#,
            pintar(self.tinta),
            self.ancho
        )
    }
    pub fn controles(&mut self, ui: &mut egui::Ui, actual: &mut Option<usize>, pluma: &mut bool) {
        ui.horizontal(|ui| {
            ui.selectable_value(pluma, true, "Pluma y nodos");
            ui.selectable_value(pluma, false, "Mover capa");
        });
        ui.small(
            "Clic para añadir un punto. Arrastra para curvar. Mantén Alt para separar los mandos.",
        );
        ui.horizontal(|ui| {
            ui.color_edit_button_srgb(&mut self.tinta);
            ui.label("Trazo");
            ui.add(
                egui::DragValue::new(&mut self.ancho)
                    .range(0.0..=1024.)
                    .speed(0.1)
                    .suffix(" px"),
            );
        });
        ui.horizontal(|ui| {
            ui.color_edit_button_srgb(&mut self.color);
            ui.checkbox(&mut self.relleno, "Relleno");
            ui.checkbox(&mut self.cerrar, "Cerrar");
        });
        if let Some(i) = *actual
            && i < self.nodos.len()
        {
            ui.separator();
            ui.label(format!("Punto {} de {}", i + 1, self.nodos.len()));
            let mut p = self.nodos[i].p;
            ui.horizontal(|ui| {
                for (x, t) in p.iter_mut().zip(["X ", "Y "]) {
                    ui.add(
                        egui::DragValue::new(x)
                            .speed(0.1)
                            .prefix(t)
                            .range(-100000.0..=100000.0),
                    );
                }
            });
            if p != self.nodos[i].p {
                self.mover(i, 0, p);
            }
            ui.checkbox(&mut self.nodos[i].unido, "Mandos simétricos");
            ui.horizontal_wrapped(|ui| {
                if ui.button("Suave").clicked() {
                    self.suavizar(i);
                }
                if ui.button("Esquina").clicked() {
                    self.nodos[i].entra = p;
                    self.nodos[i].sale = p;
                }
                if ui.button("Quitar punto").clicked() {
                    self.nodos.remove(i);
                    *actual = None;
                }
            });
        }
    }
}
