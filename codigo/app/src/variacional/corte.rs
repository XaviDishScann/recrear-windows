//! Corte binario por empuje y reetiquetado, sin recursión.
//! La fuente representa `false` y el sumidero representa `true`.

use std::collections::VecDeque;

#[derive(Clone, Copy)]
struct Arco {
    destino: usize,
    inverso: usize,
    // Un enlace no dirigido puede acumular hasta dos veces su peso original.
    residual: i64,
}

/// Distancia al sumidero por arcos con capacidad residual. Se recorre el
/// grafo al revés a partir de los vértices con demanda pendiente. El valor
/// n indica que ningún camino lleva a una demanda.
fn distancias(red: &[Vec<Arco>], saldo: &[i128], altura: &mut [usize]) {
    let n = red.len();
    altura.fill(n);
    let mut cola = VecDeque::new();
    for (i, &s) in saldo.iter().enumerate() {
        if s < 0 {
            altura[i] = 0;
            cola.push_back(i);
        }
    }
    while let Some(i) = cola.pop_front() {
        for a in &red[i] {
            let j = a.destino;
            if altura[j] == n && red[j][a.inverso].residual > 0 {
                altura[j] = altura[i] + 1;
                cola.push_back(j);
            }
        }
    }
}

/// Minimiza la suma de costes unarios y los pesos de los enlaces cuyos
/// extremos reciben valores distintos. Los extremos indexan `unarios`.
/// En caso de empate devuelve la intersección de los conjuntos `true` óptimos.
pub(super) fn minimizar(unarios: &[[u32; 2]], enlaces: &[(u32, u32, u32)]) -> Vec<bool> {
    let n = unarios.len();
    let mut red = vec![Vec::<Arco>::new(); n];
    for &(a, b, peso) in enlaces {
        if a == b || peso == 0 {
            continue;
        }
        let (i, j) = (a as usize, b as usize);
        let (ida, vuelta) = (red[i].len(), red[j].len());
        red[i].push(Arco {
            destino: j,
            inverso: vuelta,
            residual: i64::from(peso),
        });
        red[j].push(Arco {
            destino: i,
            inverso: ida,
            residual: i64::from(peso),
        });
    }

    // Restar el menor de los dos unarios elimina una constante de energía.
    // La fuente entrega todo su aporte inicial y cada sumidero local absorbe
    // lo que recibe hasta agotar su demanda. Un saldo puede reunir aportes
    // de muchos vértices, por eso se acumula con más bits que cada arco.
    let mut saldo: Vec<i128> = unarios
        .iter()
        .map(|&[a, b]| i128::from(b) - i128::from(a))
        .collect();
    let mut altura = vec![0; n];
    distancias(&red, &saldo, &mut altura);
    let mut activos: VecDeque<_> = (0..n).filter(|&i| saldo[i] > 0 && altura[i] < n).collect();
    let mut cursor = vec![0; n];
    let mut cambios = 0;
    while let Some(i) = activos.pop_front() {
        while saldo[i] > 0 && altura[i] < n {
            let k = cursor[i];
            let Some(a) = red[i].get(k).copied() else {
                // No hay salida admisible. Subir el nivel mantiene la
                // desigualdad h(i) <= h(j) + 1 en todos los arcos residuales.
                let mut nivel = n;
                for a in &red[i] {
                    if a.residual > 0 {
                        nivel = nivel.min(altura[a.destino] + 1);
                    }
                }
                debug_assert!(nivel > altura[i]);
                altura[i] = nivel;
                cursor[i] = 0;
                cambios += 1;
                if cambios == n {
                    // Detectar en bloque las zonas que se han desconectado.
                    distancias(&red, &saldo, &mut altura);
                    cursor.fill(0);
                    cambios = 0;
                }
                continue;
            };
            let j = a.destino;
            if a.residual == 0 || altura[i] != altura[j] + 1 {
                cursor[i] += 1;
                continue;
            }
            let envio = saldo[i].min(i128::from(a.residual));
            red[i][k].residual -= envio as i64;
            red[j][a.inverso].residual += envio as i64;
            saldo[i] -= envio;
            let previo = saldo[j];
            saldo[j] += envio;
            if previo <= 0 && saldo[j] > 0 {
                activos.push_back(j);
            }
        }
    }

    // Toda solución óptima debe incluir las demandas no satisfechas y sus
    // predecesores residuales. Este conjunto ya es óptimo porque no contiene
    // excedentes y todas sus aristas de entrada están saturadas.
    distancias(&red, &saldo, &mut altura);
    altura.into_iter().map(|h| h < n).collect()
}

#[cfg(test)]
mod tests {
    use super::minimizar;

    fn verificar(u: &[[u32; 2]], e: &[(u32, u32, u32)]) {
        let mut minimo = u128::MAX;
        let mut comunes = usize::MAX;
        for x in 0..(1usize << u.len()) {
            let bit = |i: usize| (x >> i) & 1;
            let mut coste = 0u128;
            for (i, par) in u.iter().enumerate() {
                coste += u128::from(par[bit(i)]);
            }
            for &(i, j, peso) in e {
                if bit(i as usize) != bit(j as usize) {
                    coste += u128::from(peso);
                }
            }
            if coste < minimo {
                minimo = coste;
                comunes = x;
            } else if coste == minimo {
                comunes &= x;
            }
        }
        let esperado: Vec<_> = (0..u.len()).map(|i| comunes & (1 << i) != 0).collect();
        assert_eq!(minimizar(u, e), esperado, "unarios {u:?}, enlaces {e:?}");
    }

    #[test]
    fn exhaustivo_hasta_cuatro_vertices() {
        // Todas las ternas de preferencias y pesos 0, 1 o 2 por enlace.
        for n in 0u32..=4 {
            for mut a in 0..3u32.pow(n) {
                let mut u = Vec::new();
                for _ in 0..n {
                    u.push([[0, 2], [1, 1], [2, 0]][(a % 3) as usize]);
                    a /= 3;
                }
                for mut b in 0..3u32.pow(n * n.saturating_sub(1) / 2) {
                    let mut e = Vec::new();
                    for i in 0..n {
                        for j in 0..i {
                            e.push((j, i, b % 3));
                            b /= 3;
                        }
                    }
                    verificar(&u, &e);
                }
            }
        }
    }

    #[test]
    fn desempata_por_inclusion_en_componentes_desconectadas() {
        let u = [[3, 0], [0, 3], [1, 1], [1, 1], [2, 0], [0, 0], [5, 5]];
        let mut e = [(0, 1, 4), (2, 3, 9), (4, 5, 8)];
        verificar(&u, &e);
        let minimo = [false, false, false, false, true, true, false];
        assert_eq!(minimizar(&u, &e), minimo);
        e.reverse();
        assert_eq!(minimizar(&u, &e), minimo);
    }

    #[test]
    fn capacidades_grandes_enlaces_paralelos_y_bucles() {
        let m = u32::MAX;
        let u = [[0, m], [0, m], [0, 0], [m, 0], [m - 1, 0]];
        let e = [
            (0, 2, m),
            (1, 2, m),
            (2, 3, m),
            (2, 4, m),
            (4, 2, m),
            (2, 2, m),
        ];
        verificar(&u, &e);
    }

    #[test]
    fn cadena_larga_con_dos_cortes_equivalentes() {
        let n = 150_000;
        let mut u = vec![[0, 0]; n];
        u[0] = [0, 3];
        u[n - 1] = [3, 0];
        let mut e = Vec::with_capacity(n - 1);
        for j in 1..n {
            let peso = if j == n / 4 || j == 3 * n / 4 { 1 } else { 2 };
            e.push(((j - 1) as u32, j as u32, peso));
        }
        let res = minimizar(&u, &e);
        assert_eq!(res.len(), n);
        assert!(res.iter().enumerate().all(|(i, &x)| x == (i >= 3 * n / 4)));
    }
}
