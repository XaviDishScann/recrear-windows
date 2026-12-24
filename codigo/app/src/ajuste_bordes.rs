//! Ajuste local de una partición, sin modificar la imagen ni crear etiquetas.

/// Coste de separar dos vecinos ortogonales. El salto de color debe repetirse
/// en el mismo sentido a lo largo del borde. Los cambios de signo de una
/// textura se cancelan y un punto aislado no atrae el contorno.
#[inline]
fn coste(rgba: &[u8], i: usize, j: usize, tangente: usize) -> i32 {
    let salto = |a: usize, b: usize| i32::from(rgba[a]) - i32::from(rgba[b]);
    let t = 4 * tangente;
    let mut contraste = 0;
    for c in 0..3 {
        let a = 4 * i + c;
        let b = 4 * j + c;
        let d = salto(a, b);
        let apoyo = salto(a - t, b - t) + salto(a + t, b + t);
        contraste = contraste.max(d.abs().min(d.signum() * apoyo));
    }
    // Penalización positiva y simétrica, con semiamplitud a 24 niveles.
    const ESCALA: i32 = 24 * 24;
    20 + 80 * ESCALA / (ESCALA + contraste * contraste)
}

/// Solo se mueve un punto si cada una de las dos regiones ocupa un arco
/// continuo del anillo de ocho vecinos. Con al menos tres posiciones por
/// arco, ambos tocan el centro por un lado y siguen conectados sin él.
/// Esto protege componentes, agujeros, extremos finos y uniones múltiples.
#[inline]
pub(super) fn vecino_admisible(rgba: &[u8], w: usize, etiquetas: &[u32], i: usize) -> Option<u32> {
    let origen = etiquetas[i];
    let norte = i - w;
    let sur = i + w;
    let lados = [norte, i + 1, sur, i - 1];
    let destino = lados.iter().map(|&j| etiquetas[j]).find(|&e| e != origen)?;
    let anillo = [
        norte,
        norte + 1,
        i + 1,
        sur + 1,
        sur,
        sur - 1,
        i - 1,
        norte - 1,
    ];
    let alfa = rgba[4 * i + 3];
    if alfa == 0 {
        return None;
    }
    let mut anterior = etiquetas[norte - 1];
    let mut cambios = 0;
    let mut propios = 0;
    for j in anillo {
        let e = etiquetas[j];
        if (e != origen && e != destino) || rgba[4 * j + 3] != alfa {
            return None;
        }
        cambios += i32::from(e != anterior);
        propios += i32::from(e == origen);
        anterior = e;
    }
    if cambios != 2 || !(3..=5).contains(&propios) {
        return None;
    }
    Some(destino)
}

fn candidato(rgba: &[u8], w: usize, etiquetas: &[u32], i: usize) -> Option<u32> {
    let destino = vecino_admisible(rgba, w, etiquetas, i)?;
    let norte = i - w;
    let sur = i + w;
    let anillo = [
        norte,
        norte + 1,
        i + 1,
        sur + 1,
        sur,
        sur - 1,
        i - 1,
        norte - 1,
    ];

    // Ganancia exacta de energía de Potts para las ocho aristas afectadas.
    // Recortar una esquina en color plano no basta para superar el margen.
    const DIAGONAL: i32 = 8;
    const MARGEN: i32 = 2 * DIAGONAL;
    let mut ganancia = 0;
    for (k, j) in anillo.into_iter().enumerate() {
        let peso = match k {
            0 | 4 => coste(rgba, i, j, 1),
            2 | 6 => coste(rgba, i, j, w),
            _ => DIAGONAL,
        };
        ganancia += if etiquetas[j] == destino { peso } else { -peso };
    }
    (ganancia > MARGEN).then_some(destino)
}

/// Dos barridos en sentidos opuestos. Las decisiones se aplican de una en
/// una para que dos movimientos simultáneos no puedan romper un puente.
/// Conserva el marco, las discontinuidades de alfa y las entradas inválidas.
pub fn refinar(rgba: &[u8], w: usize, h: usize, etiquetas: &mut [u32]) {
    let n = etiquetas.len();
    if w < 3 || h < 3 || w.checked_mul(h) != Some(n) || n.checked_mul(4) != Some(rgba.len()) {
        return;
    }
    // Limitar el total de píxeles que puede ceder cada región en ambos
    // barridos. Las regiones de menos de 32 píxeles no ceden ninguno.
    let mut disponibles = [0usize; 64];
    for &e in etiquetas.iter() {
        let Some(cuenta) = disponibles.get_mut(e as usize) else {
            return;
        };
        *cuenta += 1;
    }
    for cuenta in &mut disponibles {
        *cuenta /= 32;
    }
    for inverso in [false, true] {
        for y in 1..h - 1 {
            for k in y * w + 1..(y + 1) * w - 1 {
                let i = if inverso { n - 1 - k } else { k };
                let saldo = &mut disponibles[etiquetas[i] as usize];
                if *saldo == 0 {
                    continue;
                }
                if let Some(destino) = candidato(rgba, w, etiquetas, i) {
                    etiquetas[i] = destino;
                    *saldo -= 1;
                }
            }
        }
    }
}
