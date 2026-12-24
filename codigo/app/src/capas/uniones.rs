//! Inspección local en resolución nativa, sin abrir la referencia de evaluación.
//! La discrepancia es una señal para revisar. No afirma qué capa es correcta.
use super::{Capa, Plano};
use std::cmp::Reverse;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) struct Union {
    /// Píxel de la activa con un vecino axial de la otra a derecha o abajo.
    pub x: usize,
    pub y: usize,
    pub activa: usize,
    pub otra: usize,
    /// Pares axiales donde no hay unanimidad sobre la presencia de un borde.
    pub desacuerdos: usize,
    /// Pares visibles en que al menos uno de los tres mapas observa un borde.
    pub contactos: usize,
    /// Cuadros 2×2 donde se encuentran al menos tres capas visibles actuales.
    pub cruces: usize,
}

// El límite del recorte de análisis queda fuera de ambas ventanas de medida.
const HALO: usize = 40;
const RADIO: usize = 24;
const CENTRO: usize = 7;
const MAX_CANDIDATAS: usize = 160;

#[derive(Default, Clone, Copy)]
struct Candidata {
    i: usize,
    j: usize,
    calidad: usize,
    contactos: usize,
    cruces: usize,
}

fn cruce(m: &[u8], i: usize, w: usize) -> bool {
    let mut capas = 0u64;
    for v in [m[i], m[i + 1], m[i + w], m[i + w + 1]] {
        if v != 0 {
            capas |= 1u64 << (v - 1);
        }
    }
    capas.count_ones() >= 3
}

// Las mismas restricciones que impone proponer_revision, incluso cuando la
// superposición de dos capas ocurre en otro extremo de la imagen.
fn compatibles(a: &Capa, b: &Capa) -> bool {
    if a.tinta != b.tinta || a.opacidad != b.opacidad {
        return false;
    }
    let [x, y] = a.posicion.map(|v| v as usize);
    let [u, v] = b.posicion.map(|v| v as usize);
    let (izq, der) = (x.max(u), (x + a.w).min(u + b.w));
    if izq >= der {
        return true;
    }
    for fila in y.max(v)..(y + a.h).min(v + b.h) {
        let ia = (fila - y) * a.w + izq - x;
        let ib = (fila - v) * b.w + izq - u;
        for k in 0..der - izq {
            if a.pixeles[4 * (ia + k) + 3] != 0 && b.pixeles[4 * (ib + k) + 3] != 0 {
                return false;
            }
        }
    }
    true
}

fn cerca(a: usize, b: usize, w: usize, distancia: usize) -> bool {
    let dx = (a % w).abs_diff(b % w);
    let dy = (a / w).abs_diff(b / w);
    dx * dx + dy * dy < distancia * distancia
}

/// Un pase barato por todos los contactos. En cada baldosa se favorecen los
/// encuentros de varias capas y los contactos con poco contraste de color.
/// Los puntos de esta fase aún no son propuestas ni participan en la medición.
fn localizar(p: &Plano, m: &[u8], px: &[u8]) -> Vec<Candidata> {
    let (w, h) = (p.w, p.h);
    let paso = (w.min(h) / 32).clamp(18, 64);
    let cols = w.div_ceil(paso);
    let mut celdas = vec![Candidata::default(); cols * h.div_ceil(paso)];
    let mut habil = [false; super::MAX_CAPAS + 1];
    for (i, c) in p.capas.iter().enumerate() {
        let [x, y] = c.posicion;
        habil[i + 1] = c.visible
            && c.opacidad > 0
            && x >= 0
            && y >= 0
            && x as usize + c.w <= w
            && y as usize + c.h <= h;
    }
    let mut validas = [[None; super::MAX_CAPAS]; super::MAX_CAPAS];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if !habil[m[i] as usize] {
                continue;
            }
            let derecha = if x + 1 < w { i + 1 } else { i };
            let abajo = if y + 1 < h { i + w } else { i };
            if m[derecha] == m[i] && m[abajo] == m[i] {
                continue;
            }
            let c = &mut celdas[(y / paso) * cols + x / paso];
            let junta = x + 1 < w && y + 1 < h && cruce(m, i, w);
            let mut contado = false;
            for j in [derecha, abajo] {
                if m[j] == m[i] || !habil[m[j] as usize] {
                    continue;
                }
                let (a, b) = ((m[i].min(m[j]) - 1) as usize, (m[i].max(m[j]) - 1) as usize);
                if !*validas[a][b].get_or_insert_with(|| compatibles(&p.capas[a], &p.capas[b])) {
                    continue;
                }
                c.contactos += 1;
                if junta && !contado {
                    c.cruces += 1;
                    contado = true;
                }
                let salto = (0..4)
                    .map(|k| px[4 * i + k].abs_diff(px[4 * j + k]) as usize)
                    .sum::<usize>();
                let calidad = 1024 - salto + usize::from(junta) * 1024;
                if calidad > c.calidad {
                    c.i = i;
                    c.j = j;
                    c.calidad = calidad;
                }
            }
        }
    }
    celdas.retain(|c| c.contactos > 0);
    celdas.sort_by_key(|c| {
        Reverse((
            c.calidad + 32 * c.cruces.min(8) + c.contactos.min(96),
            c.contactos,
        ))
    });
    let mut candidatas: Vec<Candidata> = Vec::new();
    for c in celdas {
        if candidatas.iter().all(|d| !cerca(c.i, d.i, w, paso / 2)) {
            candidatas.push(c);
            if candidatas.len() == MAX_CANDIDATAS {
                break;
            }
        }
    }
    candidatas
}

#[derive(Default)]
struct Votos {
    contactos: usize,
    desacuerdos: usize,
    cruces: usize,
    // Las dos alternativas coinciden entre sí y discrepan de la edición.
    contra: usize,
}
impl Votos {
    fn valor(&self) -> usize {
        // Prior que evita que una única arista aislada gane por porcentaje.
        1000 * (self.desacuerdos + self.contra) / (8 + self.contactos)
    }
}

fn medir(
    c: Candidata,
    w: usize,
    h: usize,
    m: &[u8],
    px: &[u8],
) -> Result<Option<(usize, Union)>, String> {
    let (x, y) = (c.i % w, c.i / w);
    let (x0, y0) = (x.saturating_sub(HALO), y.saturating_sub(HALO));
    let (x1, y1) = ((x + HALO + 1).min(w), (y + HALO + 1).min(h));
    let (an, al) = (x1 - x0, y1 - y0);
    let mut rgba = Vec::with_capacity(4 * an * al);
    let mut capas = 0u64;
    for fila in y0..y1 {
        let p = fila * w + x0;
        rgba.extend_from_slice(&px[p * 4..(p + an) * 4]);
        for &k in &m[p..p + an] {
            if k != 0 {
                capas |= 1u64 << (k - 1);
            }
        }
    }
    let k = capas.count_ones() as usize;
    // Con igual presupuesto de regiones y sin imponer los identificadores
    // de la partición actual. Solo se comparan decisiones de adyacencia.
    let (a, _, _) = super::asignar(&rgba, an, al, k, false)?;
    let (b, _, _) = crate::detalle::separar(&rgba, an, al, k)?;
    let mut cerca = Votos::default();
    let mut total = Votos::default();
    let fin_x = (x + RADIO + 1).min(w);
    let fin_y = (y + RADIO + 1).min(h);
    for v in y.saturating_sub(RADIO)..fin_y {
        for u in x.saturating_sub(RADIO)..fin_x {
            let i = v * w + u;
            let local = (v - y0) * an + (u - x0);
            let distancia = u.abs_diff(x).max(v.abs_diff(y));
            if u + 1 < fin_x && v + 1 < fin_y && cruce(m, i, w) {
                total.cruces += 1;
                if distancia < CENTRO {
                    cerca.cruces += 1;
                }
            }
            if m[i] == 0 {
                continue;
            }
            for (ok, paso, d) in [(u + 1 < fin_x, 1, 1), (v + 1 < fin_y, w, an)] {
                if !ok || m[i + paso] == 0 {
                    continue;
                }
                let actual = m[i] != m[i + paso];
                let distinto_a = a[local] != a[local + d];
                let distinto_b = b[local] != b[local + d];
                if !actual && !distinto_a && !distinto_b {
                    continue;
                }
                let dif = actual != distinto_a || actual != distinto_b;
                let contra = dif && distinto_a == distinto_b;
                total.contactos += 1;
                total.desacuerdos += dif as usize;
                total.contra += contra as usize;
                if distancia
                    .max(((i + paso) % w).abs_diff(x))
                    .max(((i + paso) / w).abs_diff(y))
                    <= CENTRO
                {
                    cerca.contactos += 1;
                    cerca.desacuerdos += dif as usize;
                    cerca.contra += contra as usize;
                }
            }
        }
    }
    if cerca.desacuerdos == 0 {
        return Ok(None);
    }
    let puntuacion =
        (2 * cerca.valor() + total.valor()) * (10 + 3 * cerca.cruces.min(3) + total.cruces.min(3));
    Ok(Some((
        puntuacion,
        Union {
            x,
            y,
            activa: (m[c.i] - 1) as usize,
            otra: (m[c.j] - 1) as usize,
            desacuerdos: total.desacuerdos,
            contactos: total.contactos,
            cruces: total.cruces,
        },
    )))
}

/// Orden estable, incluso al empatar. Nunca mueve píxeles del plano.
pub(crate) fn detectar(plano: &Plano) -> Result<Vec<Union>, String> {
    let (w, h) = (plano.w, plano.h);
    if w == 0
        || h == 0
        || w.checked_mul(h).is_none_or(|n| n > super::MAX_LIENZO)
        || plano.capas.len() > super::MAX_CAPAS
    {
        return Err("Dimensiones o número de capas no válidos.".into());
    }
    if plano
        .capas
        .iter()
        .filter(|c| c.visible && c.opacidad > 0)
        .count()
        < 2
    {
        return Ok(vec![]);
    }
    let m = plano.propietarios(None);
    let px = plano.componer(None);
    let mut zonas = Vec::new();
    for c in localizar(plano, &m, &px) {
        if let Some(p) = medir(c, w, h, &m, &px)? {
            zonas.push(p);
        }
    }
    zonas.sort_by_key(|(p, u)| Reverse((*p, u.desacuerdos)));
    let mut out: Vec<Union> = vec![];
    for (_, u) in zonas {
        if out
            .iter()
            .all(|v| !cerca(u.y * w + u.x, v.y * w + v.x, w, RADIO + CENTRO))
        {
            out.push(u);
            if out.len() == 40 {
                break;
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::{path::PathBuf, time::Instant};

    fn comprobar(p: &Plano) {
        let m = p.propietarios(None);
        let px = p.componer(None);
        let inicio = Instant::now();
        let lista = detectar(p).unwrap();
        eprintln!(
            "{}×{} · {} capas · {} sugerencias en {:.3} s · primera {:?}",
            p.w,
            p.h,
            p.capas.len(),
            lista.len(),
            inicio.elapsed().as_secs_f64(),
            lista.first()
        );
        assert!(!lista.is_empty() && lista.len() <= 40);
        assert_eq!(detectar(p).unwrap(), lista);
        assert_eq!(m, p.propietarios(None));
        assert!(px == p.componer(None));
        for (n, u) in lista.iter().enumerate() {
            assert!(u.x < p.w && u.y < p.h && u.activa != u.otra);
            let i = u.y * p.w + u.x;
            assert_eq!(m[i] as usize, u.activa + 1);
            assert!(
                (u.x + 1 < p.w && m[i + 1] as usize == u.otra + 1)
                    || (u.y + 1 < p.h && m[i + p.w] as usize == u.otra + 1)
            );
            assert!(u.desacuerdos > 0 && u.desacuerdos <= u.contactos);
            assert!(
                lista[..n]
                    .iter()
                    .all(|v| !cerca(i, v.y * p.w + v.x, p.w, RADIO + CENTRO))
            );
        }
        let mut oculto = p.clone();
        for c in oculto.capas.iter_mut().skip(1) {
            c.visible = false;
        }
        assert!(detectar(&oculto).unwrap().is_empty());
        let mut opacidad = p.clone();
        for (i, c) in opacidad.capas.iter_mut().enumerate() {
            c.opacidad = (i + 1) as u8;
        }
        assert!(detectar(&opacidad).unwrap().is_empty());
    }

    #[test]
    #[ignore = "requiere foto local de comprobación"]
    fn foto_real() {
        let ruta = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("comprobar/castillo_foto.jpg");
        let foto = crate::trabajo::abrir(&ruta).unwrap();
        let p = Plano::nuevo_con_modo(&foto, 8, false).unwrap();
        comprobar(&p);
    }

    #[test]
    #[ignore = "requiere PSD local de Piezas"]
    fn piezas_real() {
        let ruta = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../salida/pruebas15final/Piezas separadas.psd");
        let d = crate::trabajo::abrir(&ruta).unwrap();
        comprobar(d.capas_psd.as_ref().unwrap());
    }
}
