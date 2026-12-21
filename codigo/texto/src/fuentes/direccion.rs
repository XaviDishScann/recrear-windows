//! Orden visual de una línea. El texto que recibe HarfRust sigue en orden
//! lógico para conservar las ligaduras, los diacríticos y la unión árabe.
use super::Corrida;
use std::ops::Range;
use unicode_bidi::{BidiClass, BidiInfo, bidi_class};

pub(super) fn recorrer(texto: &str, chars: &[char], mut aplicar: impl FnMut(Range<usize>, bool)) {
    // La ruta habitual en latín evita calcular niveles y crear tablas por cara.
    if !chars.iter().any(|&c| {
        c >= '\u{0590}'
            && matches!(
                bidi_class(c),
                BidiClass::R
                    | BidiClass::AL
                    | BidiClass::AN
                    | BidiClass::RLE
                    | BidiClass::RLO
                    | BidiClass::RLI
            )
    }) {
        aplicar(0..chars.len(), false);
        return;
    }

    let info = BidiInfo::new(texto, None);
    // Los niveles y límites de unicode-bidi se expresan en bytes UTF-8.
    let bytes: Vec<_> = texto.char_indices().map(|(i, _)| i).collect();
    let a_indice = |b| bytes.partition_point(|&i| i < b);
    for parrafo in &info.paragraphs {
        let (niveles, tramos) = info.visual_runs(parrafo, parrafo.range.clone());
        for t in tramos {
            aplicar(
                a_indice(t.start)..a_indice(t.end),
                niveles[t.start].is_rtl(),
            );
        }
    }
}

impl Corrida {
    /// Número de espacios a la izquierda de cada posición visual.
    pub(super) fn espacios(&self, chars: &[char]) -> Vec<usize> {
        let mut cuenta = vec![0; chars.len() + 1];
        for g in &self.glifos {
            if chars[g.ch as usize] == ' ' {
                cuenta[g.visual as usize + 1] = 1;
            }
        }
        for i in 1..cuenta.len() {
            cuenta[i] += cuenta[i - 1];
        }
        cuenta
    }

    /// Límites físicos para reemplazar un tramo lógico de la línea.
    /// Una selección bidireccional puede ocupar dos intervalos disjuntos.
    /// En tal caso, o si se corta una ligadura, no hay un rectángulo válido.
    pub(super) fn limites(&self, a: usize, b: usize) -> Option<(usize, usize)> {
        let existe = |k| self.glifos.iter().any(|g| g.ch as usize == k);
        if !existe(a) || (b < self.nch as usize && !existe(b)) {
            return None;
        }
        let dentro = |g: &super::Glifo| (a..b).contains(&(g.ch as usize));
        let i = self.glifos.iter().position(dentro)?;
        let j = self.glifos.iter().rposition(dentro)? + 1;
        self.glifos[i..j].iter().all(dentro).then_some((i, j))
    }
}

impl super::Cara {
    /// Posición horizontal de cada hueco lógico, incluido el del final.
    /// En una ligadura se interpola el avance. En un cambio de dirección un
    /// hueco puede tener dos posiciones, se prefiere la que sigue al carácter
    /// anterior salvo si otro hueco ya la utiliza (afinidad del cursor).
    pub fn posiciones(&self, texto: &str, size: f64, sp: f64, ws: f64) -> Vec<f64> {
        let c = self.componer(texto, sp.abs() > 1e-9);
        let n = c.nch as usize;
        let espacios = c.espacios(&texto.chars().collect::<Vec<_>>());
        let mut x = vec![0.0; n + 1];
        let mut antes = vec![0; n + 1];
        let mut despues = vec![0; n + 1];

        let mut i = 0;
        while let Some(g) = c.glifos.get(i) {
            i += 1;
            while c.glifos.get(i).is_some_and(|otro| otro.ch == g.ch) {
                i += 1;
            }
            let siguiente = c.glifos.get(i);
            let ancho = siguiente.map_or(c.avance, |t| t.origen) as f64 - g.origen as f64;
            let largo = (siguiente.map_or(c.nch, |t| t.visual) - g.visual) as usize;
            for j in 0..largo {
                let v = g.visual as usize + j;
                let k = g.ch as usize + if g.rtl { largo - 1 - j } else { j };
                antes[k] = v + usize::from(g.rtl);
                despues[k + 1] = v + usize::from(!g.rtl);
                x[v] = (g.origen as f64 + ancho * j as f64 / largo as f64) * size;
            }
        }
        x[n] = c.avance as f64 * size;
        for (k, v) in x.iter_mut().enumerate() {
            *v += sp * k as f64 + ws * espacios[k] as f64;
        }

        despues[0] = antes[0];
        antes[n] = despues[n];
        if antes == despues {
            return despues.into_iter().map(|v| x[v]).collect();
        }
        resolver(&antes, &despues)
            .into_iter()
            .map(|v| x[v])
            .collect()
    }
}

// Cada frontera tiene hasta dos posiciones, y en una posición coinciden
// como máximo dos fronteras. Si el extremo de una cifra obliga a cambiar
// la afinidad, se continúa por la cadena de fronteras hasta el primer hueco.
// Los dos extremos lógicos no admiten elección y se insertan al final.
fn resolver(antes: &[usize], despues: &[usize]) -> Vec<usize> {
    let n = antes.len() - 1;
    let mut posiciones = vec![0; n + 1];
    let mut usado = vec![None; n + 1];
    for k in (1..n).chain([0, n]) {
        let mut hueco = k;
        let mut pos = despues[k];
        for _ in 0..=n {
            posiciones[hueco] = pos;
            let Some(otro) = usado[pos].replace(hueco) else {
                break;
            };
            if antes[otro] == despues[otro] {
                break;
            }
            pos = if antes[otro] == pos {
                despues[otro]
            } else {
                antes[otro]
            };
            hueco = otro;
        }
    }
    posiciones
}

#[cfg(test)]
mod tests {
    use super::*;

    fn orden(texto: &str) -> String {
        let chars = texto.chars().collect::<Vec<_>>();
        let mut salida = String::new();
        recorrer(texto, &chars, |r, rtl| {
            if rtl {
                salida.extend(chars[r].iter().rev());
            } else {
                salida.extend(&chars[r]);
            }
        });
        salida
    }

    #[test]
    fn tramos_visuales_preservan_los_digitos_y_los_indices_utf8() {
        assert_eq!(orden(""), "");
        assert_eq!(orden("¡niñez! 23"), "¡niñez! 23");
        assert_eq!(orden("אב 123 גד"), "דג 123 בא");
        assert_eq!(orden("A ٤٥٦ عرب"), "A برع ٤٥٦");
        assert_eq!(orden("ABC אב 42"), "ABC 42 בא");
    }

    #[test]
    fn cambios_de_sentido_con_numeros_conservan_todos_los_huecos() {
        // Índices lógicos de «ABC אב 42», orden físico «ABC 42 בא».
        let a = [0, 1, 2, 3, 9, 8, 7, 4, 5, 6];
        let d = [0, 1, 2, 3, 4, 8, 7, 6, 5, 6];
        assert_eq!(resolver(&a, &d), [0, 1, 2, 3, 9, 8, 7, 4, 5, 6]);
    }
}
