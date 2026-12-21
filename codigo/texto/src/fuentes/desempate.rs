//! Elige otra muestra para distinguir caras próximas. No usa la imagen ni la
//! etiqueta de la fuente verdadera. Solo compara los dibujos de las candidatas.
use super::Cara;
use crate::lienzo::Tinta;
use std::sync::Arc;

const SONDEOS: &str =
    "骨 直 令 返 逸 糸 海 草 門 邊 辻 所 示 道 深 角 羽 船 遍 述 連 遠 適 迎 風 黃 青 今 雨 具
    字 永 好 龍 県 画 免 交 花 者 書 形 神 家 化 開 包 艹 之 さき ツシ 한글
    a g Q R G y fi rn iWi 1Il 0O ag 48 17 25 36 90 ., ابل عرض ميم ٥٢ שט יק אב
    Ж ДЯ Тт αβ ΩΦ कि कल กา বাংলা";

#[derive(Debug, Default)]
pub struct Sugerencia {
    /// Vacío si no se encontró un contraste útil.
    pub texto: String,
    pub pares: usize,
    pub separados: usize,
    pub ensayados: usize,
}

// Pintar a dos tamaños y centrar por la caja de tinta reduce la dependencia
// del tamaño, los márgenes, la línea base y la fase de la cuadrícula.
fn mascaras(caras: &[Arc<Cara>], s: &str, tam: f64) -> Option<Vec<Vec<u8>>> {
    let mut centros = Vec::with_capacity(caras.len());
    let (mut w, mut h) = (0.0f32, 0.0f32);
    for c in caras {
        let path = c.trazo(s, tam, 0.0, 0.0, 0.0);
        let b = path.bounds();
        w = w.max(b.width());
        h = h.max(b.height());
        if b.is_empty() || !b.is_finite() || w > 200.0 || h > 100.0 {
            return None;
        }
        centros.push(((b.left + b.right) * 0.5, (b.top + b.bottom) * 0.5));
    }
    let (w, h) = (w.ceil() as usize + 2, h.ceil() as usize + 2);
    let mut tinta = Tinta::nueva(w, h);
    Some(
        caras
            .iter()
            .zip(centros)
            .map(|(c, (x, y))| {
                let p = c.trazo(
                    s,
                    tam,
                    0.0,
                    w as f64 / 2.0 - x as f64,
                    h as f64 / 2.0 - y as f64,
                );
                tinta.pintar(&p).to_vec()
            })
            .collect(),
    )
}

fn distancia(a: &[u8], b: &[u8]) -> f32 {
    if a == b {
        return 0.0;
    }
    let (mut diferencia, mut total) = (0u32, 0u32);
    for (&x, &y) in a.iter().zip(b) {
        diferencia += x.abs_diff(y) as u32;
        total += x as u32 + y as u32;
    }
    diferencia as f32 / total.max(1) as f32
}

fn elegir(opciones: &[(&str, Vec<f32>)], pares: usize, limite: usize) -> Sugerencia {
    const MINIMO: f32 = 0.06;
    let mut pendientes: Vec<_> = (0..pares).collect();
    let mut elegidos = vec![];
    for _ in 0..limite {
        let puntuar = |distancias: &[f32]| {
            let mut cubre = 0;
            let mut margen = 0.0;
            for &i in &pendientes {
                if distancias[i] >= MINIMO {
                    cubre += 1;
                    margen += distancias[i];
                }
            }
            (cubre, margen)
        };
        let Some((texto, distancias)) = opciones.iter().max_by(|a, b| {
            let (na, ma) = puntuar(&a.1);
            let (nb, mb) = puntuar(&b.1);
            na.cmp(&nb).then(ma.total_cmp(&mb))
        }) else {
            break;
        };
        let anterior = pendientes.len();
        pendientes.retain(|&i| distancias[i] < MINIMO);
        if pendientes.len() == anterior {
            break;
        }
        elegidos.push(*texto);
        if pendientes.is_empty() {
            break;
        }
    }
    Sugerencia {
        texto: elegidos.join(" "),
        pares,
        separados: pares - pendientes.len(),
        ensayados: opciones.len(),
    }
}

/// Selección voraz de hasta seis grupos que cubran el mayor número de pares
/// aún sin distinguir. Trabajo local en un hilo, acotado a cuarenta caras.
/// El resultado es una propuesta de glifos para inspeccionar en el original.
pub fn sugerir(caras: &[Arc<Cara>], limite: usize) -> Sugerencia {
    if !(2..=40).contains(&caras.len()) || limite == 0 {
        return Sugerencia::default();
    }
    let pares = caras.len() * (caras.len() - 1) / 2;
    let mut opciones = Vec::new();
    for s in SONDEOS.split_whitespace() {
        if !caras.iter().all(|c| s.chars().all(|ch| c.tiene(ch as u32))) {
            continue;
        }
        let Some(a) = mascaras(caras, s, 23.0) else {
            continue;
        };
        let Some(b) = mascaras(caras, s, 43.0) else {
            continue;
        };
        let mut distancias = Vec::with_capacity(pares);
        for i in 1..caras.len() {
            for j in 0..i {
                let d = distancia(&a[i], &a[j]).min(distancia(&b[i], &b[j]));
                distancias.push(d);
            }
        }
        opciones.push((s, distancias));
    }
    elegir(&opciones, pares, limite.min(6))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn el_segundo_sondeo_debe_separar_pares_nuevos() {
        let d = vec![
            ("A", vec![0.42, 0.52, 0.0]),
            ("B", vec![0.4, 0.4, 0.0]),
            ("C", vec![0.0, 0.0, 0.2]),
        ];
        let r = elegir(&d, 3, 3);
        assert_eq!(r.texto, "A C");
        assert_eq!(r.separados, 3);
        assert_eq!(elegir(&d, 3, 1).separados, 2);
        assert!(elegir(&[("D", vec![0.02])], 1, 1).texto.is_empty());
    }
}
