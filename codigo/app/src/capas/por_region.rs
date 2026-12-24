//! Concordancia de los límites de cada región visible, incluido el fondo.
//! La asignación usa áreas y se decide antes de puntuar las aristas.
use serde_json::{Value, json};
use std::collections::BTreeMap;

const MAX: usize = 65;

// Algoritmo húngaro con coste -intersección, índices desde 1 y columna
// auxiliar 0. Las filas y columnas de relleno valen cero. En los empates
// se conserva el primer camino encontrado en el orden de aparición.
fn asignar(areas: &[[u64; MAX]], nr: usize, np: usize) -> Vec<Option<usize>> {
    let n = nr.max(np);
    let mut u = vec![0i128; n + 1];
    let mut v = vec![0i128; n + 1];
    let mut fila = vec![0; n + 1];
    let mut anterior = vec![0; n + 1];
    for i in 1..=n {
        fila[0] = i;
        let mut j = 0;
        let mut minimo = vec![i128::MAX; n + 1];
        let mut vista = vec![false; n + 1];
        loop {
            vista[j] = true;
            let f = fila[j];
            let (mut delta, mut siguiente) = (i128::MAX, 0);
            for k in 1..=n {
                if vista[k] {
                    continue;
                }
                let coste = -i128::from(areas[f - 1][k - 1]) - u[f] - v[k];
                if coste < minimo[k] {
                    minimo[k] = coste;
                    anterior[k] = j;
                }
                if minimo[k] < delta {
                    delta = minimo[k];
                    siguiente = k;
                }
            }
            for k in 0..=n {
                if vista[k] {
                    u[fila[k]] += delta;
                    v[k] -= delta;
                } else {
                    minimo[k] -= delta;
                }
            }
            j = siguiente;
            if fila[j] == 0 {
                break;
            }
        }
        while j != 0 {
            let k = anterior[j];
            fila[j] = fila[k];
            j = k;
        }
    }
    let mut pareja = vec![None; nr];
    for j in 1..=np {
        let i = fila[j] - 1;
        if i < nr && areas[i][j - 1] > 0 {
            pareja[i] = Some(j - 1);
        }
    }
    pareja
}

struct Limites {
    referencia: [u64; MAX],
    prediccion: [u64; MAX],
    comunes: Vec<[u64; MAX]>,
}

impl Limites {
    fn nuevos() -> Self {
        Self {
            referencia: [0; MAX],
            prediccion: [0; MAX],
            comunes: vec![[0; MAX]; MAX],
        }
    }

    // Una arista interior pertenece a las dos regiones que toca. Cada
    // pareja posible de regiones recibe un único acierto en esa arista.
    // Estos contadores por clase no se suman para calcular el F1 global.
    fn arista(&mut self, (r, p): (usize, usize), (s, q): (usize, usize)) {
        if r != s {
            self.referencia[r] += 1;
            self.referencia[s] += 1;
        }
        if p != q {
            self.prediccion[p] += 1;
            self.prediccion[q] += 1;
            if r != s {
                self.comunes[r][p] += 1;
                self.comunes[r][q] += 1;
                self.comunes[s][p] += 1;
                self.comunes[s][q] += 1;
            }
        }
    }
}

fn puntuacion(tp: u64, suma: u128, pareja: bool) -> (Option<f64>, Option<bool>) {
    if !pareja {
        return (Some(0.), Some(false));
    }
    if suma == 0 {
        return (None, None);
    }
    let numerador = 200 * u128::from(tp);
    (
        Some(numerador as f64 / suma as f64),
        Some(numerador >= 98 * suma),
    )
}

pub(super) fn medir(
    w: usize,
    h: usize,
    pred: &[u8],
    referencia: &[u8],
    paso: usize,
) -> Option<Value> {
    let n = w.checked_mul(h)?;
    if n == 0 || paso == 0 || pred.len() != n || referencia.len() != n.checked_mul(paso)? {
        return None;
    }
    let mut etiquetas = BTreeMap::<&[u8], usize>::new();
    let mut indices = [MAX; 256];
    let mut np = 0;
    let mut areas = vec![[0u64; MAX]; MAX];
    let mut pix_ref = [0u64; MAX];
    let mut pix_pred = [0u64; MAX];
    let mut limites = Limites::nuevos();
    // Solo hace falta recordar una fila de ordinales, sin copiar colores.
    let mut arriba = vec![(0u8, 0u8); w];
    let mut anterior = (0, 0);
    for (i, (&id, color)) in pred.iter().zip(referencia.chunks_exact(paso)).enumerate() {
        let orden = etiquetas.len();
        let r = *etiquetas.entry(color).or_insert(orden);
        let p = &mut indices[usize::from(id)];
        if *p == MAX {
            *p = np;
            np += 1;
        }
        let p = *p;
        if r >= MAX || p >= MAX {
            return None;
        }
        areas[r][p] += 1;
        pix_ref[r] += 1;
        pix_pred[p] += 1;
        let x = i % w;
        if x > 0 {
            limites.arista((r, p), anterior);
        }
        if i >= w {
            let (s, q) = arriba[x];
            limites.arista((r, p), (usize::from(s), usize::from(q)));
        }
        arriba[x] = (r as u8, p as u8);
        anterior = (r, p);
    }
    let nr = etiquetas.len();
    let pareja = asignar(&areas, nr, np);
    let mut usada = [false; MAX];
    let mut filas = Vec::with_capacity(nr + np);
    let mut todas = Some(true);
    let mut agregar = |r: Option<usize>, p: Option<usize>| {
        let br = r.map_or(0, |i| limites.referencia[i]);
        let bp = p.map_or(0, |j| limites.prediccion[j]);
        let tp = r.zip(p).map_or(0, |(i, j)| limites.comunes[i][j]);
        let (f1, cumple) = puntuacion(
            tp,
            u128::from(br) + u128::from(bp),
            r.is_some() && p.is_some(),
        );
        if cumple != Some(true) && todas != Some(false) {
            todas = cumple;
        }
        filas.push(json!({
            "id_ref":r.map(|i|i+1), "id_pred":p.map(|j|j+1),
            "pixeles_ref":r.map_or(0,|i|pix_ref[i]), "pixeles_pred":p.map_or(0,|j|pix_pred[j]),
            "tp":tp, "fp":bp-tp, "fn":br-tp, "f1_exacto_pct":f1, "cumple_98":cumple
        }));
    };
    for (i, p) in pareja.into_iter().enumerate() {
        if let Some(j) = p {
            usada[j] = true;
        }
        agregar(Some(i), p);
    }
    for (j, &asignada) in usada[..np].iter().enumerate() {
        if !asignada {
            agregar(None, Some(j));
        }
    }
    Some(json!({
        "etiquetas_ref":nr, "etiquetas_pred":np, "tolerancia_px":0,
        "todas_cumplen_98":todas, "filas":filas
    }))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn asignacion_entera_frente_a_permutaciones() {
        let permutaciones = [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ];
        let mut a = [[0u64; MAX]; 3];
        for mut bits in 0u64..512 {
            for fila in &mut a {
                for valor in &mut fila[..3] {
                    *valor = bits & 1;
                    bits >>= 1;
                }
            }
            let mejor = permutaciones
                .iter()
                .map(|p| a[0][p[0]] + a[1][p[1]] + a[2][p[2]])
                .max()
                .unwrap();
            let elegida = asignar(&a, 3, 3);
            let suma: u64 = elegida
                .iter()
                .enumerate()
                .map(|(i, j)| j.map_or(0, |j| a[i][j]))
                .sum();
            assert_eq!(suma, mejor);
        }
    }

    #[test]
    fn rectangular_y_desempate() {
        let mut a = [[0u64; MAX]; 3];
        a[0][..2].copy_from_slice(&[9, 8]);
        a[1][0] = 7;
        a[2][0] = 1;
        assert_eq!(asignar(&a, 3, 2), [Some(1), Some(0), None]);
        let a = [[1u64; MAX]; 2];
        assert_eq!(asignar(&a, 2, 2), [Some(0), Some(1)]);
    }

    #[test]
    fn solo_cuentan_aristas_coincidentes() {
        let mut l = Limites::nuevos();
        l.arista((0, 2), (1, 0));
        l.arista((0, 2), (0, 0));
        l.arista((0, 2), (1, 2));
        assert_eq!(
            (l.referencia[0], l.prediccion[2], l.comunes[0][2]),
            (2, 2, 1)
        );
        assert_eq!(l.comunes[1][0], 1);
        assert_eq!(l.comunes[1][1], 0);
    }

    #[test]
    fn umbral_exacto_y_ausencias() {
        assert_eq!(puntuacion(49, 100, true), (Some(98.), Some(true)));
        assert_eq!(puntuacion(49, 101, true).1, Some(false));
        assert_eq!(puntuacion(0, 0, true), (None, None));
        assert_eq!(puntuacion(0, 0, false), (Some(0.), Some(false)));
        assert!(medir(usize::MAX, 2, &[], &[], 1).is_none());
        assert!(medir(1, 1, &[], &[], 0).is_none());
    }
}
