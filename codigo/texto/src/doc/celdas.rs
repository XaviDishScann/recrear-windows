//! Separar valores que el lector reunió en una línea pese a estar a ambos
//! lados de una regla. El texto ya está leído. No se infieren dígitos nuevos.
use super::{Img, Prop, rayas};

/// Agrupa el símbolo de moneda o porcentaje con el valor anterior. Si el
/// lector vio las propias rayas, estas delimitan los grupos sin ambigüedad.
fn valores(texto: &str) -> Option<Vec<String>> {
    let mut grupos = Vec::new();
    if texto.contains(['|', '¦']) {
        grupos.extend(
            texto
                .split(['|', '¦'])
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from),
        );
    } else {
        for t in texto.split_whitespace() {
            if matches!(t, "%" | "€" | "$" | "£" | "¥") {
                let g = grupos.last_mut()?;
                g.push(' ');
                g.push_str(t);
            } else {
                grupos.push(t.to_string());
            }
        }
    }
    if !(2..=32).contains(&grupos.len())
        || grupos.iter().any(|s| {
            s.chars().filter(char::is_ascii_digit).count() < 2 || s.chars().any(char::is_alphabetic)
        })
    {
        return None;
    }
    Some(grupos)
}

/// Se exige contraste con el papel a ambos lados, dentro y fuera del renglón.
/// Un «1» o la barra de una referencia no se prolongan más allá de la caja.
fn separadores(src: &Img, q: &Prop) -> Vec<(usize, usize)> {
    let radio = (1.35 * q.h).ceil() as isize;
    let margen = (0.35 * q.h).max(4.0);
    let inicio = ((q.cx - q.w / 2.0 + margen).ceil() as usize).max(6);
    let fin = ((q.cx + q.w / 2.0 - margen) as usize).min(src.w.saturating_sub(6));
    let mut reglas: Vec<(usize, usize)> = Vec::new();
    for x in inicio..fin {
        let y = (q.cy + (x as f64 - q.cx) * q.ang.tan()).floor() as isize;
        let mut n = 0;
        let mut centro = 0;
        for dy in -radio..=radio {
            let fila = y + dy;
            if !(0..src.h as isize).contains(&fila) {
                continue;
            }
            let luz = |i| {
                let [r, g, b, _] = src.px(i, fila as usize);
                (r as i32 + 2 * g as i32 + b as i32) / 4
            };
            let contraste = luz(x - 3).max(luz(x - 6)).min(luz(x + 3).max(luz(x + 6))) - luz(x);
            if contraste >= 38 {
                n += 1;
                if dy.abs() as f64 <= 0.5 * q.h {
                    centro += 1;
                }
            }
        }
        if (n as f64) < (1.65 * q.h).max(q.h + 7.0) || (centro as f64) < q.h * 0.60 {
            continue;
        }
        match reglas.last_mut() {
            Some((_, fin)) if x == *fin => *fin += 1,
            _ => reglas.push((x, x + 1)),
        }
    }
    reglas
}

pub(super) fn separar(src: &Img, q: &Prop) -> Option<Vec<Prop>> {
    if !q.usar
        || !(5.0..=80.0).contains(&q.h)
        || q.w < 2.5 * q.h
        || q.ang.abs() > 0.015
        || q.text.len() > 1024
        || !q.text.contains([' ', '|', '¦'])
    {
        return None;
    }
    let grupos = valores(&q.text)?;
    let reglas = separadores(src, q);
    if reglas.len() + 1 != grupos.len() || reglas.iter().any(|(a, b)| b - a > 5) {
        return None;
    }
    let mut inicio = q.cx - q.w / 2.0;
    let mut salida = Vec::new();
    for (k, texto) in grupos.into_iter().enumerate() {
        let fin = reglas.get(k).map_or(q.cx + q.w / 2.0, |r| r.0 as f64);
        if fin - inicio < 0.4 * q.h {
            return None;
        }
        let cx = (inicio + fin) / 2.0;
        let mut celda = Prop {
            text: texto,
            cx,
            cy: q.cy + (cx - q.cx) * q.ang.tan(),
            w: fin - inicio,
            h: q.h,
            ang: q.ang,
            conf: q.conf,
            usar: true,
            split: true,
            found: q.found,
            ..Default::default()
        };
        // La caja del lector puede incluir el margen de la celda. Ajustar a
        // su tinta y abandonar todo el corte si algún grupo queda sin apoyo.
        let r = rayas(src, &celda)?;
        let (x0, x1) = r.tinta;
        let (y0, y1) = r.banda;
        if y1 - y0 < 4.0 || x1 - x0 < 0.35 * (y1 - y0) {
            return None;
        }
        let (u, v) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        celda.cx += u * q.ang.cos() - v * q.ang.sin();
        celda.cy += v * q.ang.cos() + u * q.ang.sin();
        celda.w = x1 - x0 + 1.0;
        celda.h = q.h.min(y1 - y0 + 2.0);
        salida.push(celda);
        if let Some(r) = reglas.get(k) {
            inicio = r.1 as f64;
        }
    }
    Some(salida)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn muestra() -> (Img, Prop) {
        let mut img = Img::blanca(112, 60);
        for y in 25..35 {
            for x in [15, 19, 23, 27, 70, 74, 78, 82] {
                img.rgba[(y * 112 + x) * 4..(y * 112 + x) * 4 + 3].fill(0);
            }
        }
        let p = Prop {
            cx: 53.,
            cy: 30.,
            w: 90.,
            h: 12.,
            usar: true,
            conf: 93.,
            text: "31.08 64.57".into(),
            ..Default::default()
        };
        (img, p)
    }
    fn trazo(im: &mut Img, x: usize, h: usize) {
        for y in 30 - h..30 + h {
            im.rgba[(y * 112 + x) * 4..(y * 112 + x) * 4 + 3].fill(80);
        }
    }
    #[test]
    fn conserva_decimales_y_moneda() {
        let (mut im, mut p) = muestra();
        trazo(&mut im, 54, 26);
        trazo(&mut im, 55, 26);
        p.text = "31.08 €| 64.57 %".into();
        let q = separar(&im, &p).unwrap();
        assert_eq!((&*q[0].text, &*q[1].text), ("31.08 €", "64.57 %"));
        assert!(q[0].cx + q[0].w / 2.0 < 54.0 && q[1].cx - q[1].w / 2.0 > 55.0);
        assert!(q.iter().all(|c| c.usar && c.split && c.words.is_none()));
    }
    #[test]
    fn ni_espacio_ni_palo_ni_linea_incompleta() {
        let (mut im, p) = muestra();
        assert!(separar(&im, &p).is_none());
        trazo(&mut im, 54, 6);
        assert!(separar(&im, &p).is_none());
        trazo(&mut im, 54, 26);
        assert!(separar(&im, &p).is_some());
        trazo(&mut im, 63, 26);
        assert!(separar(&im, &p).is_none());
    }
    #[test]
    fn no_corta_prosa_ni_celdas_sin_tinta() {
        let (mut im, mut p) = muestra();
        trazo(&mut im, 54, 26);
        p.text = "Contrato 25 12".into();
        assert!(separar(&im, &p).is_none());
        p.text = "11 21".into();
        for y in 0..im.h {
            im.rgba[(y * 112 + 60) * 4..(y * 112 + 112) * 4].fill(255);
        }
        assert!(separar(&im, &p).is_none());
    }
}
