//! Ajustes locales en RGBA8 recto. Los radios y desplazamientos se guardan en
//! unidades de lienzo para que no dependan del tamaño de la vista previa.

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Modo {
    #[default]
    Normal,
    Multiplicar,
    Trama,
    Superposicion,
    LuzSuave,
    Oscurecer,
    Aclarar,
    Diferencia,
    Suma,
}

impl Modo {
    const TODOS: [Self; 9] = [
        Self::Normal,
        Self::Multiplicar,
        Self::Trama,
        Self::Superposicion,
        Self::LuzSuave,
        Self::Oscurecer,
        Self::Aclarar,
        Self::Diferencia,
        Self::Suma,
    ];

    fn nombre(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Multiplicar => "Multiplicar",
            Self::Trama => "Trama",
            Self::Superposicion => "Superposición",
            Self::LuzSuave => "Luz suave",
            Self::Oscurecer => "Oscurecer",
            Self::Aclarar => "Aclarar",
            Self::Diferencia => "Diferencia",
            Self::Suma => "Suma",
        }
    }

    /// Color en la intersección de las dos coberturas, con canales en 0..=1.
    fn canal(self, fondo: f32, capa: f32) -> f32 {
        match self {
            Self::Normal => capa,
            Self::Multiplicar => fondo * capa,
            Self::Trama => fondo + capa - fondo * capa,
            Self::Superposicion if fondo <= 0.5 => 2.0 * fondo * capa,
            Self::Superposicion => 1.0 - 2.0 * (1.0 - fondo) * (1.0 - capa),
            Self::LuzSuave if capa <= 0.5 => fondo - (1.0 - 2.0 * capa) * fondo * (1.0 - fondo),
            Self::LuzSuave => {
                let d = if fondo <= 0.25 {
                    ((16.0 * fondo - 12.0) * fondo + 4.0) * fondo
                } else {
                    fondo.sqrt()
                };
                fondo + (2.0 * capa - 1.0) * (d - fondo)
            }
            Self::Oscurecer => fondo.min(capa),
            Self::Aclarar => fondo.max(capa),
            Self::Diferencia => (fondo - capa).abs(),
            Self::Suma => (fondo + capa).min(1.0),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sombra {
    pub activa: bool,
    pub color: [u8; 3],
    pub x: f32,
    pub y: f32,
    pub radio: f32,
    pub opacidad: f32,
}

impl Default for Sombra {
    fn default() -> Self {
        Self {
            activa: false,
            color: [0; 3],
            x: 6.0,
            y: 8.0,
            radio: 12.0,
            opacidad: 0.4,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Efectos {
    pub opacidad: f32,
    pub modo: Modo,
    pub exposicion: f32,
    pub contraste: f32,
    pub saturacion: f32,
    pub temperatura: f32,
    pub blanco_negro: bool,
    pub nitidez: f32,
    pub desenfoque: f32,
    pub grano: f32,
    pub desgaste: f32,
    pub semilla: u32,
    pub sombra: Sombra,
}

impl Default for Efectos {
    fn default() -> Self {
        Self {
            opacidad: 1.0,
            modo: Modo::Normal,
            exposicion: 0.0,
            contraste: 0.0,
            saturacion: 0.0,
            temperatura: 0.0,
            blanco_negro: false,
            nitidez: 0.0,
            desenfoque: 0.0,
            grano: 0.0,
            desgaste: 0.0,
            semilla: 1,
            sombra: Sombra::default(),
        }
    }
}

const EXPOSICION: std::ops::RangeInclusive<f32> = -4.0..=4.0;
const DESENFOQUE: std::ops::RangeInclusive<f32> = 0.0..=64.0;
const DESPLAZAMIENTO: std::ops::RangeInclusive<f32> = -512.0..=512.0;
const RADIO_SOMBRA: std::ops::RangeInclusive<f32> = 0.0..=128.0;

fn porcentaje(ui: &mut egui::Ui, nombre: &str, valor: &mut f32, con_signo: bool) {
    let min = if con_signo { -100.0 } else { 0.0 };
    let mut p = *valor * 100.0;
    if ui
        .add(
            egui::Slider::new(&mut p, min..=100.0)
                .integer()
                .suffix(" %")
                .text(nombre),
        )
        .changed()
    {
        *valor = p / 100.0;
    }
}

impl Efectos {
    pub fn validar(&self) -> bool {
        let s = &self.sombra;
        EXPOSICION.contains(&self.exposicion)
            && DESENFOQUE.contains(&self.desenfoque)
            && DESPLAZAMIENTO.contains(&s.x)
            && DESPLAZAMIENTO.contains(&s.y)
            && RADIO_SOMBRA.contains(&s.radio)
            && [self.contraste, self.saturacion, self.temperatura]
                .iter()
                .all(|x| (-1.0..=1.0).contains(x))
            && [
                self.opacidad,
                self.nitidez,
                self.grano,
                self.desgaste,
                s.opacidad,
            ]
            .iter()
            .all(|x| (0.0..=1.0).contains(x))
    }

    pub fn controles(&mut self, ui: &mut egui::Ui) {
        ui.scope(|ui| {
            ui.spacing_mut().slider_width = (ui.available_width() - 164.0).clamp(56.0, 110.0);
            ui.horizontal(|ui| {
                ui.label("Fusión");
                egui::ComboBox::from_id_salt("fusion_creativa")
                    .width(ui.available_width())
                    .selected_text(self.modo.nombre())
                    .show_ui(ui, |ui| {
                        for modo in Modo::TODOS {
                            ui.selectable_value(&mut self.modo, modo, modo.nombre());
                        }
                    })
                    .response
                    .accessible_name("Modo de fusión");
            });
            porcentaje(ui, "Opacidad", &mut self.opacidad, false);
            ui.collapsing("Luz y color", |ui| {
                ui.add(
                    egui::Slider::new(&mut self.exposicion, EXPOSICION)
                        .step_by(0.05)
                        .max_decimals(2)
                        .suffix(" EV")
                        .text("Exposición"),
                );
                porcentaje(ui, "Contraste", &mut self.contraste, true);
                porcentaje(ui, "Temperatura", &mut self.temperatura, true);
                ui.add_enabled_ui(!self.blanco_negro, |ui| {
                    porcentaje(ui, "Saturación", &mut self.saturacion, true);
                });
                ui.checkbox(&mut self.blanco_negro, "Blanco y negro");
            });
            ui.collapsing("Enfoque", |ui| {
                porcentaje(ui, "Nitidez", &mut self.nitidez, false);
                ui.add(
                    egui::Slider::new(&mut self.desenfoque, DESENFOQUE)
                        .step_by(0.1)
                        .max_decimals(1)
                        .suffix(" px")
                        .text("Desenfoque"),
                );
            });
            ui.collapsing("Textura", |ui| {
                porcentaje(ui, "Grano", &mut self.grano, false);
                porcentaje(ui, "Desgaste", &mut self.desgaste, false);
                ui.horizontal(|ui| {
                    ui.label("Semilla");
                    ui.add(egui::DragValue::new(&mut self.semilla))
                        .accessible_name("Semilla de textura");
                    if ui.small_button("Variar").clicked() {
                        self.semilla = self.semilla.wrapping_add(1);
                    }
                });
            });
            ui.collapsing("Sombra", |ui| {
                let s = &mut self.sombra;
                ui.horizontal(|ui| {
                    ui.checkbox(&mut s.activa, "Proyectar sombra");
                    ui.color_edit_button_srgb(&mut s.color)
                        .accessible_name("Color de sombra");
                });
                ui.add_enabled_ui(s.activa, |ui| {
                    porcentaje(ui, "Opacidad", &mut s.opacidad, false);
                    for (nombre, valor) in [("Horizontal", &mut s.x), ("Vertical", &mut s.y)] {
                        ui.add(
                            egui::Slider::new(valor, DESPLAZAMIENTO)
                                .integer()
                                .logarithmic(true)
                                .suffix(" px")
                                .text(nombre),
                        );
                    }
                    ui.add(
                        egui::Slider::new(&mut s.radio, RADIO_SOMBRA)
                            .step_by(0.5)
                            .max_decimals(1)
                            .suffix(" px")
                            .text("Radio"),
                    );
                });
            });
            if ui.small_button("Restablecer efectos").clicked() {
                *self = Self::default();
            }
        });
    }

    pub fn aplicar(&self, rgba: &mut [u8], w: usize, h: usize, escala: f32) {
        if !lienzo_valido(rgba.len(), w, h, escala) || !self.validar() {
            return;
        }
        let color = self.exposicion != 0.0
            || self.contraste != 0.0
            || self.saturacion != 0.0
            || self.temperatura != 0.0
            || self.blanco_negro;
        if color || self.grano > 0.0 || self.desgaste > 0.0 {
            let tabla = self.tabla_color();
            let saturacion = if self.blanco_negro {
                0.0
            } else {
                1.0 + self.saturacion
            };
            let paso = escala.recip().min(1e9);
            rgba.par_chunks_exact_mut(w * 4)
                .enumerate()
                .for_each(|(y, fila)| {
                    let v = (y as f32 + 0.5) * paso;
                    for (x, p) in fila.chunks_exact_mut(4).enumerate() {
                        if p[3] == 0 {
                            continue;
                        }
                        let u = (x as f32 + 0.5) * paso;
                        if self.desgaste > 0.0 {
                            // Pinceladas anchas y poros irregulares en el espacio del lienzo.
                            let textura = 0.6 * manchas(u / 23.0, v / 8.0, self.semilla)
                                + 0.4 * manchas(u / 3.8, v / 2.1, self.semilla ^ 0x2683_750b);
                            let perdida = self.desgaste
                                * ((0.44 + 0.24 * self.desgaste - textura) * 4.0).clamp(0.0, 1.0);
                            p[3] = byte(p[3] as f32 * (1.0 - perdida));
                        }
                        let grano = if self.grano > 0.0 {
                            let ruido = azar(u as u32, v as u32, self.semilla ^ 0xad53_3179);
                            (ruido - 0.5) * 112.0 * self.grano
                        } else {
                            0.0
                        };
                        let r = tabla[0][p[0] as usize];
                        let g = tabla[1][p[1] as usize];
                        let b = tabla[2][p[2] as usize];
                        let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                        for (c, valor) in [r, g, b].into_iter().enumerate() {
                            p[c] = byte(luma + saturacion * (valor - luma) + grano);
                        }
                    }
                });
        }
        if self.nitidez > 0.0 {
            enfocar(rgba, w, h, self.nitidez, escala);
        }
        if self.desenfoque > 0.0 {
            difuminar::<4>(rgba, w, h, self.desenfoque * escala, [0, 0]);
        }
    }

    // Se calcula una sola vez por imagen. La exposición en pasos EV opera
    // sobre luz lineal y el contraste pivota alrededor del gris medio sRGB.
    fn tabla_color(&self) -> [[f32; 256]; 3] {
        let ev = self.exposicion.exp2();
        let t = 0.45 * self.temperatura;
        let contraste = if self.contraste > 0.0 {
            1.0 / (1.0 - 0.75 * self.contraste)
        } else {
            1.0 + self.contraste
        };
        [1.0 + t, 1.0, 1.0 - t].map(|ganancia| {
            std::array::from_fn(|i| {
                let x = i as f32 / 255.0;
                let lineal = if x <= 0.04045 {
                    x / 12.92
                } else {
                    ((x + 0.055) / 1.055).powf(2.4)
                };
                let luz = ev * ganancia * lineal;
                let srgb = if luz <= 0.0031308 {
                    luz * 12.92
                } else {
                    1.055 * luz.powf(1.0 / 2.4) - 0.055
                };
                255.0 * ((srgb - 0.5) * contraste + 0.5)
            })
        })
    }

    /// La opacidad se aplica al conjunto de capa y sombra. El modo de fusión
    /// interviene únicamente en el área compartida por la capa y el fondo.
    pub fn componer(&self, fondo: &mut [u8], capa: &[u8], w: usize, h: usize, escala: f32) {
        if self.opacidad == 0.0
            || !self.validar()
            || capa.len() != fondo.len()
            || !lienzo_valido(fondo.len(), w, h, escala)
        {
            return;
        }
        let s = &self.sombra;
        let mascara = if s.activa && s.opacidad > 0.0 {
            let mut alfa = Vec::new();
            if alfa.try_reserve_exact(w * h).is_ok() {
                alfa.extend(capa.chunks_exact(4).map(|p| p[3]));
                let desplazamiento = [s.x, s.y].map(|v| (v * escala).round() as isize);
                difuminar::<1>(&mut alfa, w, h, s.radio * escala, desplazamiento).then_some(alfa)
            } else {
                None
            }
        } else {
            None
        };
        fondo
            .par_chunks_exact_mut(w * 4)
            .zip(capa.par_chunks_exact(w * 4))
            .enumerate()
            .for_each(|(y, (a, b))| {
                let sombra = mascara.as_ref().map(|m| &m[y * w..(y + 1) * w]);
                for (x, (dst, src)) in a.chunks_exact_mut(4).zip(b.chunks_exact(4)).enumerate() {
                    if src[3] == 255 && self.opacidad == 1.0 && self.modo == Modo::Normal {
                        dst.copy_from_slice(src);
                        continue;
                    }
                    let alfa_sombra = sombra.map_or(0, |fila| fila[x]);
                    if src[3] == 0 && alfa_sombra == 0 {
                        continue;
                    }
                    let cubierto = src[3] as f32 / 255.0;
                    let ac = self.opacidad * cubierto;
                    let asom = self.opacidad
                        * (1.0 - cubierto)
                        * s.opacidad
                        * (alfa_sombra as f32 / 255.0);
                    let af = dst[3] as f32 / 255.0;
                    let resto = (1.0 - ac - asom) * af;
                    let alfa = ac + asom + resto;
                    if alfa <= 0.0 {
                        continue;
                    }
                    for i in 0..3 {
                        let f = dst[i] as f32;
                        let c = src[i] as f32;
                        let mezcla = if self.modo == Modo::Normal || af == 0.0 {
                            c
                        } else {
                            let fusion = 255.0 * self.modo.canal(f / 255.0, c / 255.0);
                            c + af * (fusion - c)
                        };
                        dst[i] = byte((f * resto + mezcla * ac + s.color[i] as f32 * asom) / alfa);
                    }
                    dst[3] = byte(255.0 * alfa);
                }
            });
    }
}

fn lienzo_valido(len: usize, w: usize, h: usize, escala: f32) -> bool {
    len > 0
        && escala.is_finite()
        && escala > 0.0
        && w.checked_mul(h).and_then(|n| n.checked_mul(4)) == Some(len)
}

fn byte(x: f32) -> u8 {
    (x + 0.5) as u8
}

// Cada muestra depende exclusivamente de la posición y de la semilla. Así
// el orden en que Rayon reparte las filas no afecta a la textura obtenida.
fn azar(x: u32, y: u32, semilla: u32) -> f32 {
    let mut z = semilla ^ x.wrapping_mul(0x9e37_79b1) ^ y.wrapping_mul(0x85eb_ca77);
    z = (z ^ (z >> 16)).wrapping_mul(0x7feb_352d);
    z = (z ^ (z >> 15)).wrapping_mul(0x846c_a68b);
    ((z ^ (z >> 16)) >> 8) as f32 / 16_777_216.0
}

fn manchas(u: f32, v: f32, semilla: u32) -> f32 {
    let (x, y) = (u as u32, v as u32);
    let (a, b) = (u.fract(), v.fract());
    let fila = |j| {
        let izquierda = azar(x, j, semilla);
        izquierda + a * (azar(x.wrapping_add(1), j, semilla) - izquierda)
    };
    let arriba = fila(y);
    arriba + b * (fila(y.wrapping_add(1)) - arriba)
}

fn enfocar(rgba: &mut [u8], w: usize, h: usize, cantidad: f32, escala: f32) {
    let mut origen = Vec::new();
    if origen.try_reserve_exact(rgba.len()).is_err() {
        return;
    }
    origen.extend_from_slice(rgba);
    let d = (escala.round() as usize).clamp(1, w.max(h));
    let fuerza = cantidad * 2.0 * escala.min(1.0);
    rgba.par_chunks_exact_mut(4 * w)
        .enumerate()
        .for_each(|(y, fila)| {
            let arriba = y.saturating_sub(d) * w;
            let abajo = (y + d).min(h - 1) * w;
            for (x, p) in fila.chunks_exact_mut(4).enumerate() {
                if p[3] == 0 {
                    continue;
                }
                let izquierda = y * w + x.saturating_sub(d);
                let derecha = y * w + (x + d).min(w - 1);
                let mut suma = [0u32; 3];
                let mut peso = 0;
                for i in [arriba + x, abajo + x, izquierda, derecha] {
                    let alfa = origen[i * 4 + 3] as u32;
                    peso += alfa;
                    for c in 0..3 {
                        suma[c] += alfa * origen[i * 4 + c] as u32;
                    }
                }
                if peso > 0 {
                    for c in 0..3 {
                        let v = p[c] as f32;
                        p[c] = byte(v + fuerza * (v - suma[c] as f32 / peso as f32));
                    }
                }
            }
        });
}

/// Filtro triangular separable. Mantiene el valor y la primera diferencia
/// de la suma ponderada, con coste constante por muestra incluso con radios
/// grandes. Los pesos usan 8 bits fraccionarios para radios subpíxel.
struct Triangulo {
    alcance: usize,
    centro: i64,
    borde: i64,
    inversa: f64,
}

impl Triangulo {
    fn nuevo(radio: f32) -> Self {
        let q = (radio.min(8192.0) * 256.0).round() as i64;
        let n = (q + 255) / 256;
        let centro = q + 256;
        let suma = centro * (2 * n + 1) - 256 * n * (n + 1);
        Self {
            alcance: n as usize,
            centro,
            borde: centro - 256 * n,
            inversa: 1.0 / suma as f64,
        }
    }

    fn linea<const N: usize>(
        &self,
        largo: usize,
        tramo: std::ops::Range<usize>,
        desplazamiento: isize,
        leer: impl Fn(usize) -> [i64; N],
        mut guardar: impl FnMut(usize, [u16; N]),
    ) {
        // El desplazamiento va en el centro del filtro, antes del recorte.
        // Así se conserva el halo de las sombras movidas hacia el interior.
        let n = self.alcance as isize;
        let limite = largo as isize + n;
        let desplazamiento = desplazamiento.clamp(-limite, limite);
        let inicio = tramo.start as isize - desplazamiento;
        let muestra = |i: isize| {
            if (i as usize) < largo {
                leer(i as usize)
            } else {
                [0; N]
            }
        };
        let mut suma = [0i64; N];
        let mut diferencia = [0i64; N];
        for i in (inicio - n).max(0)..=(inicio + n).min(largo as isize - 1) {
            let p = leer(i as usize);
            let peso = self.centro - 256 * i.abs_diff(inicio) as i64;
            for c in 0..N {
                suma[c] += peso * p[c];
                diferencia[c] += if i <= inicio { -p[c] } else { p[c] };
            }
        }
        for i in tramo {
            guardar(i, suma.map(|v| (v as f64 * self.inversa + 0.5) as u16));
            let i = i as isize - desplazamiento;
            let sale = muestra(i - n);
            let entra = muestra(i + n + 1);
            let siguiente = muestra(i + 1);
            for c in 0..N {
                suma[c] +=
                    256 * diferencia[c] + (256 - self.borde) * sale[c] + self.borde * entra[c];
                diferencia[c] += sale[c] + entra[c] - 2 * siguiente[c];
            }
        }
    }
}

/// N=1 para una máscara alfa o N=4 para la capa. El único plano intermedio
/// guarda los productos color × alfa en 16 bits, sin redondear a RGBA8
/// premultiplicado. El exterior del lienzo es transparente.
fn difuminar<const N: usize>(
    datos: &mut [u8],
    w: usize,
    h: usize,
    radio: f32,
    [dx, dy]: [isize; 2],
) -> bool {
    let filtro = Triangulo::nuevo(radio);
    if filtro.alcance == 0 && dx == 0 && dy == 0 {
        return true;
    }
    let mut temporal = Vec::new();
    if temporal.try_reserve_exact(w * h).is_err() {
        return false;
    }
    temporal.resize(w * h, [0u16; N]);
    datos
        .par_chunks_exact(w * N)
        .zip(temporal.par_chunks_exact_mut(w))
        .for_each(|(origen, destino)| {
            filtro.linea(
                w,
                0..w,
                dx,
                |x| {
                    let p = &origen[x * N..(x + 1) * N];
                    let alfa = p[N - 1] as i64;
                    std::array::from_fn(|i| {
                        if i == N - 1 {
                            255 * alfa
                        } else {
                            p[i] as i64 * alfa
                        }
                    })
                },
                |x, valor| destino[x] = valor,
            );
        });

    // Bloques de filas independientes. Cada columna comienza con el halo
    // completo para que la división en tareas no deje costuras.
    let alto = (2 * filtro.alcance).max(32).min(h);
    datos
        .par_chunks_mut(alto * w * N)
        .enumerate()
        .for_each(|(j, bloque)| {
            let y0 = j * alto;
            let y1 = y0 + bloque.len() / (w * N);
            for x in 0..w {
                filtro.linea(
                    h,
                    y0..y1,
                    dy,
                    |y| temporal[y * w + x].map(i64::from),
                    |y, valor| {
                        let pos = ((y - y0) * w + x) * N;
                        let p = &mut bloque[pos..pos + N];
                        let a = valor[N - 1] as u32;
                        p[N - 1] = ((a + 127) / 255) as u8;
                        for i in 0..N - 1 {
                            p[i] = if p[N - 1] == 0 {
                                0
                            } else {
                                ((valor[i] as u32 * 255 + a / 2) / a) as u8
                            };
                        }
                    },
                );
            }
        });
    true
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn identidad_y_limites_al_reabrir() {
        let mut fx: Efectos = serde_json::from_str("{}").unwrap();
        assert_eq!(fx, Efectos::default());
        assert!(fx.validar());
        let original = [3, 5, 9, 0, 40, 100, 207, 129];
        let mut p = original;
        fx.aplicar(&mut p, 2, 1, 0.35);
        assert_eq!(p, original);
        fx.sombra.radio = 129.0;
        assert!(!fx.validar());
        fx.sombra.radio = 128.0;
        fx.opacidad = -0.1;
        assert!(!fx.validar());
        fx.opacidad = 1.0;
        fx.temperatura = f32::NAN;
        assert!(!fx.validar());
        fx.temperatura = 1.0;
        fx.aplicar(&mut p, usize::MAX, 2, 1.0);
        fx.componer(&mut p, &original, 1, 2, 0.0);
        assert_eq!(p, original);
    }

    #[test]
    fn modos_y_fondo_transparente() {
        let referencia = [0.75, 0.1875, 0.8125, 0.375, 0.375, 0.25, 0.75, 0.5, 1.0];
        for (modo, esperado) in Modo::TODOS.into_iter().zip(referencia) {
            assert_eq!(modo.canal(0.25, 0.75), esperado, "{modo:?}");
            let fx = Efectos {
                modo,
                opacidad: 0.5,
                ..Default::default()
            };
            let mut fondo = [70, 220, 200, 0];
            fx.componer(&mut fondo, &[200, 180, 25, 128], 1, 1, 1.0);
            assert_eq!(fondo, [200, 180, 25, 64], "{modo:?}");
        }
        let mut fondo = [0, 0, 255, 128];
        Efectos::default().componer(&mut fondo, &[255, 0, 0, 128], 1, 1, 1.0);
        assert_eq!(fondo, [170, 0, 85, 192]);
    }

    #[test]
    fn luz_lineal_y_blanco_negro_conservan_alfa() {
        let mut fx = Efectos {
            exposicion: 1.0,
            ..Default::default()
        };
        let mut p = [100, 100, 100, 73];
        fx.aplicar(&mut p, 1, 1, 1.0);
        assert_eq!(p, [138, 138, 138, 73]);
        fx.exposicion = 0.0;
        fx.temperatura = 0.9;
        fx.aplicar(&mut p, 1, 1, 1.0);
        assert!(p[0] > p[1] && p[1] > p[2]);
        fx.blanco_negro = true;
        fx.aplicar(&mut p, 1, 1, 1.0);
        assert_eq!(p, [p[0], p[0], p[0], 73]);
    }

    #[test]
    fn desenfoque_y_nitidez_excluyen_los_colores_invisibles() {
        let fx = Efectos {
            nitidez: 1.0,
            desenfoque: 1.0,
            ..Default::default()
        };
        let mut datos = [0, 255, 255, 0].repeat(9);
        datos[16..20].copy_from_slice(&[255, 0, 0, 255]);
        fx.aplicar(&mut datos, 3, 3, 1.0);
        for (p, a) in datos
            .chunks_exact(4)
            .zip([16, 32, 16, 32, 64, 32, 16, 32, 16])
        {
            assert_eq!(p, [255, 0, 0, a]);
        }
    }

    #[test]
    fn filtro_por_tramos_coincide_con_suma_directa() {
        let muestra = |i: usize| ((i * 19937 + 41) % 65026) as i64;
        for radio in [0.0, 0.25, 1.0, 3.7, 10.5, 113.0] {
            let f = Triangulo::nuevo(radio);
            for dx in [-5, 0, 9] {
                for tramo in [0..32, 32..64, 64..69] {
                    f.linea(
                        69,
                        tramo,
                        dx,
                        |i| [muestra(i)],
                        |i, [valor]| {
                            let mut referencia = 0;
                            for k in 0..69 {
                                let d = (k as isize + dx - i as isize).abs() as i64;
                                referencia += (f.centro - d * 256).max(0) * muestra(k);
                            }
                            let esperado = (referencia as f64 * f.inversa + 0.5) as u16;
                            assert_eq!(valor, esperado, "radio {radio}, dx {dx}, i {i}");
                        },
                    );
                }
            }
        }
    }

    #[test]
    fn sombra_desde_el_borde_conserva_el_halo_interior() {
        let mut fx = Efectos {
            sombra: Sombra {
                activa: true,
                color: [16, 32, 64],
                x: 1.0,
                y: 0.5,
                radio: 0.5,
                opacidad: 1.0,
            },
            ..Default::default()
        };
        let mut fondo = [0; 60];
        let mut capa = [0; 60];
        capa[..4].copy_from_slice(&[250, 250, 250, 255]);
        fx.componer(&mut fondo, &capa, 5, 3, 2.0);
        assert_eq!(fondo[..4], capa[..4]);
        assert_eq!(fondo[24..28], [16, 32, 64, 32]);
        assert_eq!(fondo[28..32], [16, 32, 64, 64]);
        fondo.fill(0);
        fx.sombra.radio = 0.0;
        fx.opacidad = 0.5;
        fx.componer(&mut fondo, &capa, 5, 3, 2.0);
        assert_eq!(fondo[24..28], [0; 4]);
        assert_eq!(fondo[28..32], [16, 32, 64, 128]);
    }

    #[test]
    fn textura_reproducible_al_guardar_y_variar_semilla() {
        let fx = Efectos {
            grano: 0.6,
            desgaste: 0.9,
            semilla: u32::MAX,
            ..Default::default()
        };
        let mut copia: Efectos = serde_json::from_slice(&serde_json::to_vec(&fx).unwrap()).unwrap();
        let original = [128, 128, 128, 255].repeat(32 * 17);
        let mut a = original.clone();
        let mut b = original.clone();
        fx.aplicar(&mut a, 32, 17, 1.0);
        copia.aplicar(&mut b, 32, 17, 1.0);
        assert_eq!(a, b);
        assert!(a.chunks_exact(4).any(|p| p[3] < 250));
        assert!(a.chunks_exact(4).any(|p| p[0] != 128));
        copia.semilla = 5;
        let mut distinta = original;
        copia.aplicar(&mut distinta, 32, 17, 1.0);
        assert_ne!(a, distinta);
    }
}
