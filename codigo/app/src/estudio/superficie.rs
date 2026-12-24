//! Vista de la edición. Reducción por área y ampliación cúbica del recorte
//! visible con los mismos límites y fases de muestreo que el comparador.
use super::Vista;
use crate::app::visor;
use eframe::egui::{self, Color32, Pos2, Rect, TextureHandle, TextureOptions};
use recrear_estudio::Estudio;

const FILTRO: TextureOptions = TextureOptions::LINEAR;
type Zona = [usize; 4];

struct Tesela {
    dibujo: Zona,
    muestras: Zona,
    uv: Rect,
    textura: TextureHandle,
}

pub(super) struct Superficie {
    dimensiones: [usize; 3],
    reticula: [usize; 2],
    ampliacion: Option<Zona>,
    partes: Vec<Tesela>,
}

impl Vista {
    pub(super) fn subir(&mut self, ctx: &egui::Context, est: &mut Estudio) {
        let l = &mut est.lienzo;
        let max = ctx.input(|i| i.max_texture_side).max(1);
        let dimensiones = [l.w, l.h, max];
        let [w, h] = [l.w, l.h];
        let fisica = self.k * self.densidad;
        let reticula = visor::reticula([w, h], fisica);
        let ampliacion = if fisica > 1.001 {
            let (x, y) = self.a_escena(self.lienzo.min);
            let (x1, y1) = self.a_escena(self.lienzo.max);
            visor::caja_visible([x, y], [x1, y1], reticula, max, true)
                .and_then(|(caja, factor)| (factor == 3).then_some(caja))
        } else {
            None
        };
        // El original es inmutable. Solo se sube al activar la vista o al cambiar el muestreo.
        // Las dos mitades comparten exactamente las mismas teselas, recorte y transformaciones.
        let plano = Plano {
            dimensiones,
            reticula,
            ampliacion,
        };
        plano.actualizar(ctx, &mut self.tex, &l.px, &l.cambios);
        l.cambios.clear();
        if self.divisor.activo {
            plano.actualizar(ctx, &mut self.divisor.original, l.original(), &[]);
        } else {
            self.divisor.original = None;
        }
    }
}

struct Plano {
    dimensiones: [usize; 3],
    reticula: [usize; 2],
    ampliacion: Option<Zona>,
}
impl Plano {
    fn actualizar(
        &self,
        ctx: &egui::Context,
        destino: &mut Option<Superficie>,
        px: &[u8],
        cambios: &[Zona],
    ) {
        let Self {
            dimensiones,
            reticula,
            ampliacion,
        } = *self;
        let [w, h, max] = dimensiones;
        let [nx, ny] = reticula;
        let factor = if ampliacion.is_some() { 3 } else { 1 };
        let muestra = |zona| {
            if reticula == [w, h] {
                visor::recorte(px, w, zona, factor)
            } else {
                visor::reducir(px, [w, h], reticula, zona)
            }
        };
        if let Some(vista) = destino.as_mut()
            && vista.dimensiones == dimensiones
            && vista.reticula == reticula
            && vista.ampliacion == ampliacion
        {
            if cambios.is_empty() {
                return;
            }
            // Los halos compartidos también deben actualizarse al editar la costura.
            let completo = cambios.contains(&[0, 0, w, h]);
            for parte in &mut vista.partes {
                if completo {
                    parte.textura.set(muestra(parte.muestras), FILTRO);
                    continue;
                }
                let [ox, oy, dx, dy] = parte.muestras;
                for &[x, y, x1, y1] in cambios {
                    // Actualizar todo texel cuya huella interseca la edición,
                    // incluso si solo cubre una fracción del píxel modificado.
                    let [x, y, x1, y1] = if ampliacion.is_some() {
                        // El cúbico utiliza hasta dos muestras vecinas en cada dirección.
                        [x.saturating_sub(2), y.saturating_sub(2), x1 + 2, y1 + 2]
                    } else {
                        [
                            x * nx / w,
                            y * ny / h,
                            (x1 * nx).div_ceil(w),
                            (y1 * ny).div_ceil(h),
                        ]
                    };
                    let (x, y, x1, y1) = (x.max(ox), y.max(oy), x1.min(dx), y1.min(dy));
                    if x < x1 && y < y1 {
                        parte.textura.set_partial(
                            [factor * (x - ox), factor * (y - oy)],
                            muestra([x, y, x1, y1]),
                            FILTRO,
                        );
                    }
                }
            }
            return;
        }
        // Un texel extra por cada lado interior completa la interpolación
        // bilineal. Se pinta solo el rectángulo central de cada tesela.
        let margen = usize::from(max > 2 && ampliacion.is_none());
        let paso = |lado: usize| if lado <= max { max } else { max - 2 * margen };
        let (ancho, alto) = (paso(nx), paso(ny));
        let [x0, y0, fin_x, fin_y] = ampliacion.unwrap_or([0, 0, nx, ny]);
        let mut partes = Vec::new();
        for y in (y0..fin_y).step_by(alto) {
            for x in (x0..fin_x).step_by(ancho) {
                let x1 = (x + ancho).min(fin_x);
                let y1 = (y + alto).min(fin_y);
                let ox = x.saturating_sub(margen);
                let oy = y.saturating_sub(margen);
                let dx = (x1 + margen).min(nx);
                let dy = (y1 + margen).min(ny);
                let muestras = [ox, oy, dx, dy];
                let punto = |u: usize, v: usize| {
                    Pos2::new(
                        (u - ox) as f32 / (dx - ox) as f32,
                        (v - oy) as f32 / (dy - oy) as f32,
                    )
                };
                partes.push(Tesela {
                    dibujo: [x, y, x1, y1],
                    muestras,
                    uv: Rect::from_min_max(punto(x, y), punto(x1, y1)),
                    textura: ctx.load_texture("estudio", muestra(muestras), FILTRO),
                });
            }
        }
        *destino = Some(Superficie {
            dimensiones,
            reticula,
            ampliacion,
            partes,
        });
    }
}

impl Superficie {
    pub(super) fn dibujar(&self, pintor: &egui::Painter, vista: &Vista) {
        let [w, h, _] = self.dimensiones;
        let [nx, ny] = self.reticula;
        let punto = |u: usize, v: usize| {
            vista.a_pantalla(
                u as f64 * w as f64 / nx as f64,
                v as f64 * h as f64 / ny as f64,
            )
        };
        for parte in &self.partes {
            let [x, y, x1, y1] = parte.dibujo;
            let r = Rect::from_min_max(punto(x, y), punto(x1, y1));
            if pintor.clip_rect().intersects(r) {
                pintor.image(parte.textura.id(), r, parte.uv, Color32::WHITE);
            }
        }
    }
}
