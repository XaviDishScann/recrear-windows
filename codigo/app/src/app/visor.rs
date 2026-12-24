//! Filtrado exclusivo de pantalla. El tamaño de la textura de respaldo
//! nunca se usa como tamaño del documento ni para calcular las coordenadas.
use eframe::egui::{self, Color32, Pos2, Rect, TextureHandle, TextureId, TextureOptions, Vec2};
use rayon::prelude::*;

pub(super) fn alinear(rect: Rect, ppp: f32) -> Rect {
    let punto = Pos2::new(
        (rect.min.x * ppp).round() / ppp,
        (rect.min.y * ppp).round() / ppp,
    );
    Rect::from_min_size(punto, rect.size())
}

pub(crate) fn reticula(tam: [usize; 2], escala: f64) -> [usize; 2] {
    tam.map(|n| ((n as f64 * escala).round() as usize).clamp(1, n))
}

// El píxel i cubre [i*origen, (i+1)*origen) en unidades de 1/destino.
// El peso de cada muestra es la intersección de ambos intervalos.
fn cobertura(
    i: usize,
    origen: usize,
    destino: usize,
) -> impl Iterator<Item = (usize, u64)> + Clone {
    let a = i * origen;
    let b = a + origen;
    (a / destino..b.div_ceil(destino)).map(move |j| {
        let inicio = (j * destino).max(a);
        let fin = ((j + 1) * destino).min(b);
        (j, (fin - inicio) as u64)
    })
}

/// Integra la huella completa del texel, incluidas las fracciones de sus bordes.
/// Las coordenadas de salida son globales para que un recorte, una tesela o
/// una edición parcial reciban exactamente los mismos pesos que la vista entera.
pub(crate) fn reducir(
    src: &[u8],
    [w, h]: [usize; 2],
    [nx, ny]: [usize; 2],
    [x0, y0, x1, y1]: [usize; 4],
) -> egui::ColorImage {
    let columnas: Vec<_> = (x0..x1).map(|x| cobertura(x, w, nx)).collect();
    let tam = [x1 - x0, y1 - y0];
    let mut pix = vec![Color32::TRANSPARENT; tam[0] * tam[1]];
    // Las sumas de pesos en X e Y son w y h. Premultiplicar con precisión
    // completa y redondear una sola vez después de integrar los dos ejes.
    let norma = w as u64 * h as u64 * 255;
    let fila = |(j, salida): (usize, &mut [Color32])| {
        let vertical = cobertura(j + y0, h, ny);
        for (pixel, horizontal) in salida.iter_mut().zip(&columnas) {
            let mut suma = [0u64; 4];
            for (v, dy) in vertical.clone() {
                for (u, dx) in (*horizontal).clone() {
                    let i = 4 * (v * w + u);
                    let peso = dx * dy * u64::from(src[i + 3]);
                    for k in 0..3 {
                        suma[k] += u64::from(src[i + k]) * peso;
                    }
                    suma[3] += 255 * peso;
                }
            }
            let [r, g, b, a] = suma.map(|c| ((c + norma / 2) / norma) as u8);
            *pixel = Color32::from_rgba_premultiplied(r, g, b, a);
        }
    };
    if pix.len() >= 65_536 {
        pix.par_chunks_mut(tam[0]).enumerate().for_each(fila);
    } else {
        pix.chunks_mut(tam[0]).enumerate().for_each(fila);
    }
    egui::ColorImage::new(tam, pix)
}

pub(super) fn textura(
    ctx: &egui::Context,
    nombre: &str,
    w: usize,
    h: usize,
    rgba: &[u8],
) -> TextureHandle {
    let max = ctx.input(|i| i.max_texture_side).max(1);
    let imagen = if w.max(h) > max {
        let escala = |n: usize| ((n * max + w.max(h) / 2) / w.max(h)).max(1);
        let [nx, ny] = [escala(w), escala(h)];
        reducir(rgba, [w, h], [nx, ny], [0, 0, nx, ny])
    } else {
        egui::ColorImage::from_rgba_unmultiplied([w, h], rgba)
    };
    ctx.load_texture(nombre, imagen, TextureOptions::LINEAR)
}

#[derive(Clone, Copy, PartialEq)]
struct Clave {
    base: TextureId,
    exacto: bool,
    caja: [usize; 4],
    factor: usize,
    reticula: [usize; 2],
}

#[derive(Default)]
pub(super) struct Detalle(Option<(Clave, TextureHandle)>);

/// Elige el recorte y su factor de muestreo. Los bloques de caché son
/// opcionales y no deben decidir si cabe la ampliación cúbica.
pub(crate) fn caja_visible(
    [x, y]: [f64; 2],
    [x1, y1]: [f64; 2],
    [nx, ny]: [usize; 2],
    max: usize,
    ampliar: bool,
) -> Option<([usize; 4], usize)> {
    let eje = |a: f64, b: f64, n: usize| {
        let inicio = (a.floor() as usize).min(n);
        let fin = (b.ceil() as usize).min(n);
        if inicio >= fin || fin - inicio > max {
            return None;
        }
        Some((inicio, fin))
    };
    let (x, x1) = eje(x, x1, nx)?;
    let (y, y1) = eje(y, y1, ny)?;
    let bloques = [
        x.saturating_sub(3) / 64 * 64,
        y.saturating_sub(3) / 64 * 64,
        ((x1 + 3).div_ceil(64) * 64).min(nx),
        ((y1 + 3).div_ceil(64) * 64).min(ny),
    ];
    if ampliar {
        if cabe_ampliacion(bloques, max) {
            return Some((bloques, 3));
        }
        // Un píxel de margen cubre la interpolación lineal final de la GPU.
        // El cúbico lee sus vecinos directamente del original, fuera de la caja.
        let ajustada = [
            x.saturating_sub(1),
            y.saturating_sub(1),
            (x1 + 1).min(nx),
            (y1 + 1).min(ny),
        ];
        if cabe_ampliacion(ajustada, max) {
            return Some((ajustada, 3));
        }
    }
    let [izq, sup, der, inf] = bloques;
    let (izq, der) = if der - izq > max { (x, x1) } else { (izq, der) };
    let (sup, inf) = if inf - sup > max { (y, y1) } else { (sup, inf) };
    Some(([izq, sup, der, inf], 1))
}

// El búfer 3× ocupa como máximo 43,2 MB más cinco filas de trabajo.
fn cabe_ampliacion([x, y, x1, y1]: [usize; 4], max: usize) -> bool {
    let (ancho, alto) = (x1 - x, y1 - y);
    3 * ancho.max(alto) <= max && ancho * alto <= 1_200_000
}

pub(crate) fn recorte(im: &[u8], w: usize, caja: [usize; 4], factor: usize) -> egui::ColorImage {
    let [x, y, d, b] = caja;
    let (nx, ny) = (d - x, b - y);
    if factor == 1 {
        if x == 0 && d == w {
            return egui::ColorImage::from_rgba_unmultiplied([nx, ny], &im[4 * y * w..4 * b * w]);
        }
        let mut px = Vec::with_capacity(nx * ny);
        for fila in y..b {
            let inicio = 4 * (fila * w + x);
            px.extend(
                im[inicio..inicio + 4 * nx]
                    .chunks_exact(4)
                    .map(|c| Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])),
            );
        }
        return egui::ColorImage::new([nx, ny], px);
    }
    // Catmull-Rom separable en las fases -1/3, 0 y +1/3, con un único
    // redondeo tras los dos ejes. Los pesos de cada eje suman 27. No
    // dependen del tamaño de la ventana ni de la posición del recorte.
    debug_assert_eq!(factor, 3);
    let (tx, ty) = (3 * nx, 3 * ny);
    let h = im.len() / (4 * w);
    let mut filas = vec![vec![[0i32; 4]; tx]; 5];
    // Conservar el rango del intervalo central en cada eje impide que los
    // lóbulos negativos creen un borde claro u oscuro en una meseta.
    let limitar =
        |valor: i32, izq: i32, der: i32| valor.clamp(27 * izq.min(der), 27 * izq.max(der));
    let ampliar = |v: usize, fila: &mut [[i32; 4]]| {
        // Incluir las dos muestras vecinas reales fuera del recorte.
        // RGB y alfa conservan el factor 255 hasta el redondeo final.
        let leer = |u: usize| {
            let xx = (x + u).saturating_sub(2).min(w - 1);
            let i = 4 * (v * w + xx);
            let a = i32::from(im[i + 3]);
            [
                i32::from(im[i]) * a,
                i32::from(im[i + 1]) * a,
                i32::from(im[i + 2]) * a,
                255 * a,
            ]
        };
        let [mut a, mut b, mut c, mut d] = [0, 1, 2, 3].map(leer);
        for u in 0..nx {
            let e = leer(u + 4);
            for k in 0..4 {
                fila[3 * u][k] = limitar(-a[k] + 9 * b[k] + 21 * c[k] - 2 * d[k], b[k], c[k]);
                fila[3 * u + 1][k] = 27 * c[k];
                fila[3 * u + 2][k] = limitar(-2 * b[k] + 21 * c[k] + 9 * d[k] - e[k], c[k], d[k]);
            }
            [a, b, c, d] = [b, c, d, e];
        }
    };
    for (v, fila) in filas.iter_mut().take(4).enumerate() {
        ampliar((y + v).saturating_sub(2).min(h - 1), fila);
    }
    let mut pix = Vec::with_capacity(tx * ty);
    for v in 0..ny {
        ampliar((y + v + 2).min(h - 1), &mut filas[4]);
        for fase in 0..3 {
            for u in 0..tx {
                let canal = |k: usize| {
                    let leer = |j: usize| filas[j][u][k];
                    let bruto = match fase {
                        0 => limitar(
                            -leer(0) + 9 * leer(1) + 21 * leer(2) - 2 * leer(3),
                            leer(1),
                            leer(2),
                        ),
                        1 => 27 * leer(2),
                        _ => limitar(
                            -2 * leer(1) + 21 * leer(2) + 9 * leer(3) - leer(4),
                            leer(2),
                            leer(3),
                        ),
                    };
                    const NORMA: i32 = 27 * 27 * 255;
                    ((bruto + NORMA / 2) / NORMA) as u8
                };
                let a = canal(3);
                pix.push(Color32::from_rgba_premultiplied(
                    canal(0).min(a),
                    canal(1).min(a),
                    canal(2).min(a),
                    a,
                ));
            }
        }
        filas.rotate_left(1);
    }
    egui::ColorImage::new([tx, ty], pix)
}

impl Detalle {
    // La ventana de cálculo se comparte entre los dos lados del comparador.
    // Mover la barra de comparación nunca altera la escala del filtro.
    pub(super) fn pintar(
        &mut self,
        p: &egui::Painter,
        r: Rect,
        ventana: Rect,
        base: &TextureHandle,
        [w, h]: [usize; 2],
        rgba: &[u8],
        pixeles: bool,
    ) {
        let visible = r.intersect(ventana);
        if !visible.is_positive() || !r.intersects(p.clip_rect()) {
            return;
        }
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.));
        let simple = || p.image(base.id(), r, uv, Color32::WHITE);
        let fisica = f64::from(r.width()) * f64::from(p.ctx().pixels_per_point()) / w as f64;
        let reticula = reticula([w, h], fisica);
        let [nx, ny] = reticula;
        let reducida = reticula != [w, h];
        let escala = r.size() / Vec2::new(nx as f32, ny as f32);
        let max = p.ctx().input(|i| i.max_texture_side).max(1);
        let completa = base.resolution() == [w, h];
        let exacto = pixeles && fisica > 1.001;
        if completa && !reducida && fisica <= 1.001 {
            self.0 = None;
            simple();
            return;
        }
        // Recortar en la retícula global conserva la fase del filtro al desplazar la vista.
        let inicio = (visible.min - r.min) / escala;
        let fin = (visible.max - r.min) / escala;
        let Some((caja, factor)) = caja_visible(
            [f64::from(inicio.x), f64::from(inicio.y)],
            [f64::from(fin.x), f64::from(fin.y)],
            reticula,
            max,
            fisica > 1.001 && !exacto,
        ) else {
            self.0 = None;
            simple();
            return;
        };
        if factor == 1 && completa && !reducida && !exacto {
            self.0 = None;
            simple();
            return;
        }
        let clave = Clave {
            base: base.id(),
            exacto,
            caja,
            factor,
            reticula,
        };
        if self.0.as_ref().is_none_or(|(k, _)| *k != clave) {
            let img = if reducida {
                reducir(rgba, [w, h], reticula, caja)
            } else {
                recorte(rgba, w, caja, factor)
            };
            self.0 = Some((
                clave,
                p.ctx()
                    .load_texture("detalle de pantalla", img, if exacto { TextureOptions::NEAREST } else { TextureOptions::LINEAR }),
            ));
        }
        let pos = |x, y| r.min + Vec2::new(x as f32, y as f32) * escala;
        let destino = Rect::from_min_max(pos(caja[0], caja[1]), pos(caja[2], caja[3]));
        p.image(self.0.as_ref().unwrap().1.id(), destino, uv, Color32::WHITE);
    }
}
