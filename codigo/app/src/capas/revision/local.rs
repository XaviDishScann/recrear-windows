//! La propagación cuesta al menos cinco unidades por paso y se detiene
//! al superar 5 × radio. En cualquier eje un paso avanza como mucho un
//! píxel. El ajuste de la banda usa una vecindad de 11 × 11, que contiene
//! además el soporte del tensor de estructura y del cálculo de distancias.
use crate::grafo_capas;
const HALO: usize = 5;

pub(super) struct Reparto {
    pub cambios: Vec<u8>,
    pub cuenta: [usize; 2],
    pub area: usize,
}

// Cortar en huecos donde dos ventanas no pueden compartir muestras.
// Se alternan los ejes para que una hilera lejana de marcas no conecte
// zonas independientes. El tope limita el trabajo para trazos adversos.
// Detener la partición antes solo hace que el recorte sea mayor.
fn ventanas<'a>(
    guias: &'a mut [[i32; 3]],
    margen: usize,
    eje: usize,
    nivel: u8,
    salida: &mut Vec<&'a [[i32; 3]]>,
) {
    if guias.len() < 2 || nivel >= 8 {
        salida.push(guias);
        return;
    }
    guias.sort_by_key(|p| p[eje]);
    let mut resto = guias;
    let mut partido = false;
    while let Some(i) = resto
        .windows(2)
        .position(|p| (p[1][eje] - p[0][eje]) as usize > 2 * margen)
    {
        let (primero, siguiente) = resto.split_at_mut(i + 1);
        ventanas(primero, margen, 1 - eje, nivel + 1, salida);
        partido = true;
        resto = siguiente;
    }
    if partido || nivel == 0 {
        ventanas(resto, margen, 1 - eje, nivel + 1, salida);
    } else {
        salida.push(resto);
    }
}

pub(super) fn aplicar(
    px: &[u8],
    w: usize,
    h: usize,
    mascara: &mut [u8],
    puntos: &[[i32; 3]],
    radio: usize,
    afinar: bool,
) -> Result<Reparto, String> {
    if radio > 768 || puntos.is_empty() {
        return Err("Revisa las guías y el alcance de la corrección.".into());
    }
    for &[x, y, tipo] in puntos {
        if x < 0 || y < 0 || x as usize >= w || y as usize >= h || !matches!(tipo, 1 | 2) {
            return Err("Guía no válida o fuera del lienzo.".into());
        }
        if px[4 * (y as usize * w + x as usize) + 3] == 0 {
            return Err("Marca solo píxeles visibles de las dos capas elegidas.".into());
        }
    }
    let mut out = Reparto {
        cambios: vec![0; mascara.len()],
        cuenta: [0, 0],
        area: 0,
    };
    let mut guias = puntos.to_vec();
    // Orden estable. Al invertir antes de deduplicar se conserva la marca más reciente.
    guias.reverse();
    guias.sort_by_key(|p| (p[1], p[0]));
    guias.dedup_by_key(|p| (p[1], p[0]));
    if radio == 0 {
        out.area = guias.len();
        for [x, y, t] in guias {
            let i = y as usize * w + x as usize;
            let nueva = 2 - t as u8;
            if mascara[i] != nueva {
                mascara[i] = nueva;
                out.cambios[i] = t as u8;
                out.cuenta[t as usize - 1] += 1;
            }
        }
        return Ok(out);
    }

    let margen = radio + if afinar { HALO } else { 0 };
    let mut grupos = Vec::new();
    ventanas(&mut guias, margen, 0, 0, &mut grupos);
    for grupo in grupos {
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
        for &[x, y, _] in grupo {
            let (x, y) = (x as usize, y as usize);
            x0 = x0.min(x.saturating_sub(margen));
            y0 = y0.min(y.saturating_sub(margen));
            x1 = x1.max((x + margen + 1).min(w));
            y1 = y1.max((y + margen + 1).min(h));
        }
        let (rw, rh) = (x1 - x0, y1 - y0);
        let n = rw * rh;
        out.area += n;
        let mut local = Vec::with_capacity(4 * n);
        let mut marcas = vec![0; n];
        for y in y0..y1 {
            local.extend_from_slice(&px[4 * (y * w + x0)..4 * (y * w + x1)]);
        }
        for &[x, y, t] in grupo {
            marcas[(y as usize - y0) * rw + x as usize - x0] = t as u8;
        }
        let destino = grafo_capas::correccion(&local, rw, rh, &marcas, radio)?;
        let indice = |j: usize| (y0 + j / rw) * w + x0 + j % rw;
        let mut propuesta = Vec::with_capacity(n);
        for (j, &t) in destino.iter().enumerate() {
            let v = if t == 0 { mascara[indice(j)] } else { 2 - t };
            if t == 0 {
                marcas[j] = 2 - v;
            }
            propuesta.push(v);
        }
        if afinar {
            crate::variacional::guiada(&local, rw, rh, &marcas, &mut propuesta)?;
        }
        for (j, &v) in propuesta.iter().enumerate() {
            let i = indice(j);
            if (marcas[j] != 0 && v != 2 - marcas[j]) || (destino[j] == 0 && v != mascara[i]) {
                return Err("Se descartó un cambio fuera de las guías.".into());
            }
            if v != mascara[i] {
                mascara[i] = v;
                out.cambios[i] = 2 - v;
                out.cuenta[1 - v as usize] += 1;
            }
        }
    }
    Ok(out)
}
