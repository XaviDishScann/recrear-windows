//! Las posiciones al pulsar y al pintar el cursor deben coincidir.
use super::{Estudio, T, ed, local};
use recrear_texto::fuentes::Cara;

fn centro(l: &ed::Lin) -> f64 {
    l.y + (l.desc - l.asc) / 2.0
}

/// Posiciones de inserción en la línea, en coordenadas locales. Componer el tramo entero
/// mantiene el kerning y evita componer y almacenar todos los prefijos. Dentro de una
/// ligadura se interpola el avance entre sus caracteres.
fn posiciones(l: &ed::Lin, cara: Option<&Cara>) -> Vec<f64> {
    let mut xs = vec![l.x0];
    for r in &l.runs {
        let mut avances = vec![0.0; r.n + 1];
        if let Some(cara) = cara {
            let c = cara.componer(&r.t, r.tr.abs() > 1e-9);
            let mut anterior = 0;
            for (k, x) in c.glifos.iter().map(|g| (g.ch as usize, g.x)).chain(std::iter::once((r.n, c.avance))) {
                if k <= anterior {
                    continue;
                }
                let a = avances[anterior];
                let paso = (x as f64 * r.size - a) / (k - anterior) as f64;
                for j in anterior + 1..=k {
                    avances[j] = a + paso * (j - anterior) as f64;
                }
                anterior = k;
            }
        } else {
            for (i, a) in avances.iter_mut().enumerate() {
                *a = i as f64 * 0.5 * r.size;
            }
        }
        // La escala horizontal ya va en el avance, el interletraje y el espacio
        // adicional entre palabras se aplican después, como en Cara::trazo_ws.
        *xs.last_mut().unwrap() = r.x;
        let mut espacios = 0;
        for (j, letra) in r.t.chars().enumerate() {
            if letra == ' ' {
                espacios += 1;
            }
            xs.push(r.x + avances[j + 1] + r.tr * (j + 1) as f64 + r.ws * espacios as f64);
        }
    }
    xs
}

impl Estudio {
    /// Índice en caracteres del hueco más cercano en el renglón pulsado.
    pub fn letra_en(&self, i: usize, p: (f64, f64)) -> Option<usize> {
        let cat = self.cat.as_ref()?.cat();
        let e = self.sc.cajas.get(i)?;
        let m = ed::maquetar(e, cat);
        let t = e.t.as_ref().map(|g| T { dx: g.dx, dy: g.dy, rot: g.rot, ..T::default() }).unwrap_or_default();
        let (x, y) = local(p, e.bb, &t);
        let distancia = |l: &ed::Lin| (centro(l) - y).abs();
        let l = m.lines.iter().min_by(|a, b| distancia(a).total_cmp(&distancia(b)))?;
        let xs = posiciones(l, ed::cara_caja(cat, e).as_deref());
        let j = (0..xs.len()).min_by(|&a, &b| (xs[a] - x).abs().total_cmp(&(xs[b] - x).abs()))?;
        Some(l.primera().unwrap_or(m.n) + j)
    }

    /// Segmento del cursor [x0, y0, x1, y1], ya girado y desplazado en la escena.
    pub fn cursor_texto(&self) -> Option<[f64; 4]> {
        let tx = self.tx.as_ref()?;
        let cat = self.cat.as_ref()?.cat();
        let e = self.sc.cajas.get(tx.i)?;
        let m = ed::maquetar(e, cat);
        let k = tx.cursor.min(m.n);
        let l = m.lines.iter().rev().find(|l| l.primera().unwrap_or(m.n) <= k)?;
        let xs = posiciones(l, ed::cara_caja(cat, e).as_deref());
        let x = *xs.get(k - l.primera().unwrap_or(m.n))?;
        let transformar = |y: f64| {
            let Some(t) = &e.t else { return (x, y) };
            let (px, py) = (e.bb[0] + e.bb[2] / 2.0, e.bb[1] + e.bb[3] / 2.0);
            let (s, c) = t.rot.to_radians().sin_cos();
            (px + t.dx + (x - px) * c - (y - py) * s, py + t.dy + (x - px) * s + (y - py) * c)
        };
        let (x0, y0) = transformar(l.y - l.asc);
        let (x1, y1) = transformar(l.y + l.desc);
        Some([x0, y0, x1, y1])
    }
}
