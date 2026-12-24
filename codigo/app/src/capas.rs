//! Capas raster sin OCR ni aprendizaje. La agrupación asigna propietarios,
//! nunca genera colores. Solo el compositor puede combinar píxeles solapados.
use crate::{grafo_capas, nativa, psd_capas, regiones, trabajo};
use std::{path::Path, sync::Arc};

pub(crate) mod archivo;
mod comparar;
pub(crate) mod uniones;
mod distancias;
mod por_region;
mod revision;
pub(crate) mod solapes;
pub(crate) use comparar::{MedicionBordes,CuentaInterior};
pub use comparar::comparar_con_escala;
pub use comparar::comparar_limites;
pub(crate) use revision::Propuesta;

const MAX_LIENZO: usize = 24_000_000;
const MAX_CAJAS: usize = 64_000_000;
pub const MAX_CAPAS: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum Metodo {
    Solapes,
    Objetos,
    Regiones,
    Cruces,
    Detalle,
    Variacional,
    Figura,
    Interiores,
    Optico,
}

impl Metodo {
    pub(crate) fn minimo(self) -> usize {
        match self {
            Self::Cruces => 3, // Fondo, disco y banda.
            Self::Solapes | Self::Optico | Self::Detalle | Self::Variacional | Self::Figura | Self::Interiores => 2,
            Self::Objetos | Self::Regiones => 1,
        }
    }
}

#[derive(Clone)]
pub struct Capa {
    pub nombre: String,
    pub visible: bool,
    pub opacidad: u8,
    pub posicion: [i32; 2],
    pub tinta: Option<[u8; 3]>,
    pub w: usize,
    pub h: usize,
    pub area: usize,
    pub media: [u8; 3],
    pixeles: Arc<[u8]>,
}
impl Capa {
    pub(crate) fn identidad(&self) -> *const u8 {
        self.pixeles.as_ptr()
    }
    pub fn contiene(&self, x: i32, y: i32) -> bool {
        let (u, v) = (
            (x - self.posicion[0]) as usize,
            (y - self.posicion[1]) as usize,
        );
        self.visible
            && self.opacidad > 0
            && u < self.w
            && v < self.h
            && u16::from(self.pixeles[4 * (v * self.w + u) + 3]) * u16::from(self.opacidad) >= 128
    }
    pub(crate) fn aplicada(&self) -> std::borrow::Cow<'_, [u8]> {
        let Some(rgb) = self.tinta else {
            return std::borrow::Cow::Borrowed(&self.pixeles);
        };
        let mut copia = self.pixeles.to_vec();
        for p in copia.chunks_exact_mut(4) {
            if p[3] != 0 {
                p[..3].copy_from_slice(&rgb);
            }
        }
        std::borrow::Cow::Owned(copia)
    }
    fn promedio(&self) -> [u8; 3] {
        let mut s = [0u64; 3];
        for p in self.pixeles.chunks_exact(4).filter(|p| p[3] != 0) {
            for i in 0..3 {
                s[i] += u64::from(p[i]);
            }
        }
        s.map(|x| (x / self.area.max(1) as u64) as u8)
    }
    fn partir(&self, mascara: &[u8]) -> Result<(Self, Self), String> {
        if mascara.len() != self.w * self.h {
            return Err("La máscara no corresponde a la capa.".into());
        }
        let mut cajas = [[self.w, self.h, 0, 0, 0]; 2];
        for (i, &m) in mascara.iter().enumerate() {
            if self.pixeles[4 * i + 3] == 0 {
                continue;
            }
            let b = &mut cajas[m as usize];
            let (u, v) = (i % self.w, i / self.w);
            b[0] = b[0].min(u);
            b[1] = b[1].min(v);
            b[2] = b[2].max(u + 1);
            b[3] = b[3].max(v + 1);
            b[4] += 1;
        }
        if cajas[0][4] == 0 || cajas[1][4] == 0 {
            return Err("El corte debe incluir parte de la capa y dejar otra parte fuera.".into());
        }
        let recortar = |k: usize| {
            let [x, y, d, b, n] = cajas[k];
            let mut r = self.clone();
            r.w = d - x;
            r.h = b - y;
            r.area = n;
            r.posicion[0] += x as i32;
            r.posicion[1] += y as i32;
            let mut datos = vec![0u8; 4 * r.w * r.h];
            for v in y..b {
                for u in x..d {
                    let i = v * self.w + u;
                    if mascara[i] as usize == k {
                        let j = 4 * ((v - y) * r.w + u - x);
                        datos[j..j + 4].copy_from_slice(&self.pixeles[4 * i..4 * i + 4]);
                    }
                }
            }
            r.pixeles = datos.into();
            r.media = r.promedio();
            r
        };
        Ok((recortar(0), recortar(1)))
    }

    /// Componente conexa de 4 vecinos respecto a una semilla fija.
    fn separar(&self, x: i32, y: i32, tolerancia: u8) -> Result<(Self, Self), String> {
        if !self.contiene(x, y) {
            return Err("Elige un píxel visible de la capa.".into());
        }
        let inicio = (y - self.posicion[1]) as usize * self.w + (x - self.posicion[0]) as usize;
        let semilla = &self.pixeles[4 * inicio..][..4];
        let umbral = 11 * u32::from(tolerancia).pow(2);
        let mut marca = vec![0u8; self.w * self.h];
        let mut cola = vec![inicio];
        marca[inicio] = 1;
        while let Some(i) = cola.pop() {
            for j in [
                i.wrapping_sub(self.w),
                i + self.w,
                if i % self.w > 0 { i - 1 } else { i },
                if i % self.w + 1 < self.w { i + 1 } else { i },
            ] {
                if j >= marca.len() || marca[j] != 0 {
                    continue;
                }
                let px = &self.pixeles[4 * j..4 * j + 4];
                let d = |k: usize| u32::from(px[k].abs_diff(semilla[k])).pow(2);
                if px[3] == 0
                    || 3 * d(0) + 6 * d(1) + 2 * d(2) > umbral
                    || px[3].abs_diff(semilla[3]) > tolerancia
                {
                    continue;
                }
                marca[j] = 1;
                cola.push(j);
            }
        }
        self.partir(&marca)
    }

    // Los vértices están en las esquinas de la cuadrícula. Barrido par-impar
    // sobre centros de píxel, con fracciones enteras y extremo derecho abierto.
    fn poligono(&self, puntos: &[[i32; 3]]) -> Result<Vec<u8>, String> {
        if !(3..=2048).contains(&puntos.len()) {
            return Err("Traza un contorno de 3 a 2.048 vértices.".into());
        }
        let mut m = vec![0u8; self.w * self.h];
        let mut cruces = Vec::new();
        for v in 0..self.h {
            let y = 2 * (self.posicion[1] as i64 + v as i64) + 1;
            cruces.clear();
            for i in 0..puntos.len() {
                let (mut a, mut b) = (puntos[i], puntos[(i + 1) % puntos.len()]);
                if a[1] > b[1] {
                    std::mem::swap(&mut a, &mut b)
                }
                let (p, q) = (2 * i64::from(a[1]), 2 * i64::from(b[1]));
                if y < p || y >= q {
                    continue;
                }
                let den = q - p;
                let num = 2 * (i64::from(a[0]) * (q - y) + i64::from(b[0]) * (y - p)) - den;
                let x = -(-num).div_euclid(2 * den) - self.posicion[0] as i64;
                cruces.push(x.clamp(0, self.w as i64) as usize);
            }
            cruces.sort_unstable();
            for par in cruces.chunks_exact(2) {
                m[v * self.w + par[0]..v * self.w + par[1]].fill(1);
            }
        }
        Ok(m)
    }

    fn guiar(&self, puntos: &[[i32; 3]], afinar: bool) -> Result<Vec<u8>, String> {
        let mut marcas = vec![0u8; self.w * self.h];
        for &[x, y, tipo] in puntos {
            if !matches!(tipo, 1 | 2) {
                return Err("Marca el interior y el exterior.".into());
            }
            if self.contiene(x, y) {
                let i = (y - self.posicion[1]) as usize * self.w + (x - self.posicion[0]) as usize;
                marcas[i] = tipo as u8;
            }
        }
        let mut mascara = grafo_capas::guiada(&self.pixeles, self.w, self.h, &marcas)?;
        if afinar {
            crate::variacional::guiada(&self.pixeles, self.w, self.h, &marcas, &mut mascara)?;
        }
        Ok(mascara)
    }
}

/// Arriba en el panel = último al componer.
#[derive(Clone)]
pub struct Plano {
    pub w: usize,
    pub h: usize,
    pub capas: Vec<Capa>,
    pub paso: usize,
    pub regiones: usize,
    pub(crate) metodo: String,
    referencia: Arc<[u8]>,
}

fn original(d: &trabajo::Documento) -> Result<Vec<u8>, String> {
    let im = &d.im;
    if im.w == 0
        || im.h == 0
        || im.w > 30000
        || im.h > 30000
        || im.w * im.h > MAX_LIENZO
        || im.rgba.len() != 4 * im.w * im.h
    {
        return Err("Capas admite hasta 24 megapíxeles y 30.000 px por lado.".into());
    }
    let Some(pre) = &im.premul else {
        return Ok(im.rgba.clone());
    };
    if pre.len() != im.rgba.len() {
        return Err("Canal alfa incompleto.".into());
    }
    let mut pix = pre.clone();
    for p in pix.chunks_exact_mut(4) {
        let a = u32::from(p[3]);
        for v in &mut p[..3] {
            let c = u32::from(*v);
            if c > a {
                return Err("Color premultiplicado inválido.".into());
            }
            let nuevo = if a == 0 { 0 } else { (c * 255 + a / 2) / a };
            if (nuevo * a + 127) / 255 != c {
                return Err("No se puede conservar la transparencia.".into());
            }
            *v = nuevo as u8;
        }
    }
    Ok(pix)
}

// La pirámide acota la memoria del grafo. En cada borde se elige el bloque
// vecino cuyo color y posición explican mejor la muestra de alta resolución.
// El color del bloque nunca sustituye al píxel original.
fn asignar(
    rgba: &[u8],
    w: usize,
    h: usize,
    maximo: usize,
    objetos: bool,
) -> Result<(Vec<u32>, usize, usize), String> {
    let mut paso = 1usize;
    while w.div_ceil(paso) * h.div_ceil(paso) > 4_000_000 {
        paso += 1;
    }
    let (nw, nh) = (w.div_ceil(paso), h.div_ceil(paso));
    let mut guia = vec![0u8; nw * nh * 4];
    for y in 0..nh {
        for x in 0..nw {
            let mut s = [0u32; 4];
            let mut n = 0u32;
            for v in y * paso..((y + 1) * paso).min(h) {
                for u in x * paso..((x + 1) * paso).min(w) {
                    let p = &rgba[4 * (v * w + u)..][..4];
                    let a = u32::from(p[3]);
                    for c in 0..3 {
                        s[c] += u32::from(p[c]) * a;
                    }
                    s[3] += a;
                    n += 1;
                }
            }
            let base = 4 * (y * nw + x);
            for c in 0..3 {
                guia[base + c] = ((s[c] + 127 * n) / (255 * n)) as u8;
            }
            guia[base + 3] = ((s[3] + n / 2) / n) as u8;
        }
    }
    let (grupos, total) = if objetos {
        crate::objetos::separar(&guia, nw, nh, maximo)?
    } else {
        let regiones = regiones::etiquetas_rgba(&guia, nw, nh)?;
        let total = regiones
            .iter()
            .enumerate()
            .filter(|(i, r)| **r as usize == *i)
            .count();
        (
            grafo_capas::agrupar(&guia, nw, nh, &regiones, maximo)?,
            total,
        )
    };
    if grupos.len() != nw * nh || grupos.iter().any(|&i| i as usize >= maximo) {
        return Err("El mapa de capas no es válido.".into());
    }
    if paso == 1 {
        return Ok((grupos, total, paso));
    }
    let mut dueno = Vec::with_capacity(w * h);
    if objetos {
        // Expandir primero las regiones completas. Después, mover un borde
        // solo cuando no desconecta ninguno de los lados de la costura.
        for y in 0..h {
            for x in 0..w {
                dueno.push(grupos[(y / paso) * nw + x / paso]);
            }
        }
    }
    for y in 0..h {
        let cy = y / paso;
        for x in 0..w {
            let cx = x / paso;
            let destino = if objetos {
                if x == 0 || y == 0 || x + 1 == w || y + 1 == h {
                    continue;
                }
                let Some(d) = crate::ajuste_bordes::vecino_admisible(rgba, w, &dueno, y * w + x)
                else {
                    continue;
                };
                Some(d)
            } else {
                None
            };
            let p = &rgba[4 * (y * w + x)..][..4];
            let a = i64::from(p[3]);
            let c = [
                (i64::from(p[0]) * a + 127) / 255,
                (i64::from(p[1]) * a + 127) / 255,
                (i64::from(p[2]) * a + 127) / 255,
                a,
            ];
            let mut mejor = (i64::MAX, 0usize);
            for v in cy.saturating_sub(1)..=(cy + 1).min(nh - 1) {
                for u in cx.saturating_sub(1)..=(cx + 1).min(nw - 1) {
                    let j = v * nw + u;
                    if let Some(d) = destino
                        && grupos[j] != d
                        && grupos[j] != dueno[y * w + x]
                    {
                        continue;
                    }
                    let centro = |z: usize, lim: usize| {
                        let fin = (z + 1) * paso;
                        (z * paso + if objetos { fin.min(lim) } else { fin }) as i64
                    };
                    let dx = (2 * x + 1) as i64 - centro(u, w);
                    let dy = (2 * y + 1) as i64 - centro(v, h);
                    let delta = |k: usize| (c[k] - i64::from(guia[4 * j + k])).pow(2);
                    let costo = (3 * delta(0) + 6 * delta(1) + 2 * delta(2) + 6 * delta(3))
                        * (paso * paso) as i64
                        + 20 * (dx * dx + dy * dy);
                    mejor = mejor.min((costo, j));
                }
            }
            if objetos {
                if mejor.0 != i64::MAX {
                    dueno[y * w + x] = grupos[mejor.1];
                }
            } else {
                dueno.push(grupos[mejor.1]);
            }
        }
    }
    Ok((dueno, total, paso))
}

impl Plano {
    pub(crate) fn de_psd(
        bytes: &[u8],
        im: &mut recrear_nucleo::entrada::Imagen,
    ) -> Result<Option<Self>, String> {
        let (w, h) = (im.w, im.h);
        let Some(leidas) = psd_capas::leer_propio(bytes, w, h)? else {
            return Ok(None);
        };
        let mut capas = Vec::with_capacity(leidas.len());
        for c in leidas {
            let area = c.rgba.chunks_exact(4).filter(|p| p[3] > 0).count();
            if area == 0 || c.x.abs_diff(0) > 60_000 || c.y.abs_diff(0) > 60_000 {
                return Err("Capa vacía o desplazada fuera del intervalo de Recrear.".into());
            }
            let mut capa = Capa {
                nombre: c.nombre,
                visible: c.visible,
                opacidad: c.opacidad,
                posicion: [c.x, c.y],
                tinta: None,
                w: c.w,
                h: c.h,
                area,
                media: [0; 3],
                pixeles: c.rgba.into(),
            };
            capa.media = capa.promedio();
            capas.push(capa);
        }
        let mut plano = Self {
            w,
            h,
            capas,
            paso: 1,
            regiones: 0,
            metodo: "PSD de Recrear".into(),
            referencia: Arc::from([]),
        };
        // Los canales de capa conservan la transparencia sin premezclar el blanco de la vista PSD.
        let rgba = plano.componer(None);
        im.premul = if rgba.chunks_exact(4).any(|p| p[3] != 255) {
            let mut pre = rgba.clone();
            for p in pre.chunks_exact_mut(4) {
                let a = u32::from(p[3]);
                for v in &mut p[..3] {
                    *v = ((u32::from(*v) * a + 127) / 255) as u8;
                }
            }
            Some(pre)
        } else {
            None
        };
        im.rgba.copy_from_slice(&rgba);
        recrear_nucleo::entrada::sobre_blanco(&mut im.rgba);
        plano.referencia = rgba.into();
        Ok(Some(plano))
    }
    pub fn nuevo(d: &trabajo::Documento, objetivo: usize) -> Result<Self, String> {
        Self::nuevo_con_modo(d, objetivo, true)
    }

    pub fn nuevo_con_modo(
        d: &trabajo::Documento,
        objetivo: usize,
        objetos: bool,
    ) -> Result<Self, String> {
        let metodo = if objetos {
            Metodo::Objetos
        } else {
            Metodo::Regiones
        };
        Self::nuevo_con_metodo(d, objetivo, metodo)
    }

    pub(crate) fn nuevo_con_metodo(
        d: &trabajo::Documento,
        objetivo: usize,
        solicitado: Metodo,
    ) -> Result<Self, String> {
        let minimo = solicitado.minimo();
        if solicitado == Metodo::Figura && objetivo != 2 {
            return Err("Figura requiere dos capas.".into());
        }
        if !(minimo..=MAX_CAPAS).contains(&objetivo) {
            return Err(format!("Elige entre {minimo} y {MAX_CAPAS} capas."));
        }
        let (w, h) = (d.im.w, d.im.h);
        let pix = original(d)?;
        let (mapa, regiones, paso, metodo) = if objetivo == 1 {
            (vec![0u32; w * h], 1, 1, "Lienzo completo")
        } else if matches!(solicitado, Metodo::Solapes | Metodo::Optico) {
            solapes::separar(&pix, w, h, objetivo, solicitado)?
        } else if solicitado == Metodo::Interiores && objetivo > 2 {
            let (m, n, paso) = crate::interiores::separar(&pix, w, h, objetivo)?;
            let nombre = if pix.chunks_exact(4).any(|p| p[3] != 255) {
                "Interiores · Detalle con transparencia"
            } else {
                "Interiores · agrupación por color y contacto"
            };
            (m, n, paso, nombre)
        } else if matches!(solicitado, Metodo::Figura | Metodo::Interiores) {
            let textura = solicitado == Metodo::Interiores;
            if pix.chunks_exact(4).any(|p| p[3] != 255)
                || crate::detalle::marco_exacto(&pix, w, h)
                || pix.chunks_exact(4).all(|p| p == &pix[..4])
            {
                let (m, n, paso) = crate::detalle::separar(&pix, w, h, 2)?;
                (
                    m,
                    n,
                    paso,
                    if textura {
                        "Interiores · Detalle en fondo uniforme o con transparencia"
                    } else {
                        "Figura · Detalle en fondo uniforme o con transparencia"
                    },
                )
            } else {
                let m = if textura {
                    crate::figura_global::separar::<true>(&pix, w, h)
                } else {
                    crate::figura_global::separar::<false>(&pix, w, h)
                };
                let n = if m.windows(2).any(|par| par[0] != par[1]) {
                    2
                } else {
                    1
                };
                (
                    m,
                    n,
                    1,
                    if textura {
                        "Interiores · textura y contorno"
                    } else {
                        "Figura · contraste y caminos de coste mínimo"
                    },
                )
            }
        } else if matches!(solicitado, Metodo::Detalle | Metodo::Variacional) {
            let (mut mapa, regiones, paso) = crate::detalle::separar(&pix, w, h, objetivo)?;
            let nombre = if solicitado == Metodo::Variacional {
                if objetivo == 2 && crate::detalle::marco_exacto(&pix, w, h) {
                    "Variacional · fondo uniforme exacto"
                } else {
                    crate::variacional::refinar(&pix, w, h, objetivo, &mut mapa)?;
                    "Variacional · optimización por cortes"
                }
            } else if objetivo == 2 {
                "Detalle · figura y fondo"
            } else {
                "Detalle · contornos multiescala"
            };
            (mapa, regiones, paso, nombre)
        } else if solicitado == Metodo::Cruces
            && let Some((etiquetas, n)) = crate::cruces::separar(&pix, w, h, objetivo)
        {
            if etiquetas.len() != w * h
                || n > objetivo
                || etiquetas.iter().any(|&v| v as usize >= n)
            {
                return Err("El mapa de cruces no es válido.".into());
            }
            let mapa = etiquetas.into_iter().map(u32::from).collect();
            (mapa, n, 1, "Cruces de discos y bandas curvas")
        } else if solicitado != Metodo::Regiones {
            let (mapa, regiones, paso, siluetas) =
                crate::objetos::interpretar(&pix, w, h, objetivo, asignar)?;
            (
                mapa,
                regiones,
                paso,
                match (solicitado, siluetas) {
                    (Metodo::Cruces, true) => "Sin cruces detectados · Objetos por siluetas",
                    (Metodo::Cruces, false) => "Sin cruces detectados · Objetos por consenso",
                    (_, true) => "Siluetas sobre fondo uniforme",
                    (_, false) => "Consenso de 12 análisis",
                },
            )
        } else {
            let (mapa, regiones, paso) = asignar(&pix, w, h, objetivo, false)?;
            (mapa, regiones, paso, "Regiones por contraste")
        };
        if mapa.len() != w * h || mapa.iter().any(|&id| id as usize >= objetivo) {
            return Err("Partición de capas inválida.".into());
        }
        let mut cajas = vec![[w, h, 0, 0, 0]; objetivo];
        for (i, &g) in mapa.iter().enumerate() {
            if pix[4 * i + 3] == 0 {
                continue;
            }
            let (x, y) = (i % w, i / w);
            let r = &mut cajas[g as usize];
            r[0] = r[0].min(x);
            r[1] = r[1].min(y);
            r[2] = r[2].max(x + 1);
            r[3] = r[3].max(y + 1);
            r[4] += 1;
        }
        let area: usize = cajas
            .iter()
            .filter(|r| r[4] > 0)
            .map(|r| (r[2] - r[0]) * (r[3] - r[1]))
            .sum();
        if area > MAX_CAJAS {
            return Err("Las máscaras ocupan demasiado. Reduce el número de capas.".into());
        }
        if area == 0 {
            return Err("La imagen es completamente transparente.".into());
        }
        let mut datos: Vec<_> = cajas
            .iter()
            .map(|r| {
                if r[4] > 0 {
                    vec![0u8; 4 * (r[2] - r[0]) * (r[3] - r[1])]
                } else {
                    Vec::new()
                }
            })
            .collect();
        for (i, &g) in mapa.iter().enumerate() {
            let p = &pix[4 * i..][..4];
            if p[3] == 0 {
                continue;
            }
            let [x0, y0, x1, _, _] = cajas[g as usize];
            let j = 4 * ((i / w - y0) * (x1 - x0) + i % w - x0);
            datos[g as usize][j..j + 4].copy_from_slice(p);
        }
        drop(mapa);
        let mut capas = Vec::new();
        for ([x, y, x1, y1, n], px) in cajas.into_iter().zip(datos) {
            if n == 0 {
                continue;
            }
            let mut c = Capa {
                nombre: format!("Recrear · Capa {:02}", capas.len() + 1),
                w: x1 - x,
                h: y1 - y,
                area: n,
                media: [0; 3],
                posicion: [x as i32, y as i32],
                pixeles: px.into(),
                opacidad: 255,
                tinta: None,
                visible: true,
            };
            c.media = c.promedio();
            capas.push(c);
        }
        let r = Self {
            w,
            h,
            capas,
            paso,
            regiones,
            metodo: metodo.into(),
            referencia: pix.into(),
        };
        if r.componer(None) != r.referencia.as_ref() {
            return Err(
                "La recomposición difiere de la imagen abierta. Se detuvo la exportación.".into(),
            );
        }
        Ok(r)
    }

    pub fn distintos(&self, px: &[u8]) -> usize {
        self.referencia
            .chunks_exact(4)
            .zip(px.chunks_exact(4))
            .filter(|(a, b)| a != b)
            .count()
    }
    pub fn extraer(&mut self, i: usize, x: i32, y: i32, tolerancia: u8) -> Result<(), String> {
        if self.capas.len() >= MAX_CAPAS {
            return Err("Se alcanzó el límite de 64 capas.".into());
        }
        let (resto, parte) = self
            .capas
            .get(i)
            .ok_or("Capa inexistente.")?
            .separar(x, y, tolerancia)?;
        self.insertar_corte(i, resto, parte)
    }

    pub fn cortar(&mut self, i: usize, puntos: &[[i32; 3]], poligono: bool) -> Result<(), String> {
        self.cortar_con_ajuste(i, puntos, poligono, false)
    }

    pub(crate) fn cortar_con_ajuste(
        &mut self,
        i: usize,
        puntos: &[[i32; 3]],
        poligono: bool,
        afinar: bool,
    ) -> Result<(), String> {
        if self.capas.len() >= MAX_CAPAS {
            return Err("Se alcanzó el límite de 64 capas.".into());
        }
        let c = self.capas.get(i).ok_or("Capa inexistente.")?;
        if puntos
            .iter()
            .any(|&[x, y, _]| x < 0 || y < 0 || x > self.w as i32 || y > self.h as i32)
        {
            return Err("Guía fuera del lienzo.".into());
        }
        let m = if poligono {
            c.poligono(puntos)?
        } else {
            c.guiar(puntos, afinar)?
        };
        let (resto, parte) = c.partir(&m)?;
        self.insertar_corte(i, resto, parte)
    }

    fn insertar_corte(&mut self, i: usize, resto: Capa, mut parte: Capa) -> Result<(), String> {
        let area: usize = self
            .capas
            .iter()
            .enumerate()
            .filter(|(k, _)| *k != i)
            .map(|(_, c)| c.w * c.h)
            .sum();
        if area + resto.w * resto.h + parte.w * parte.h > MAX_CAJAS {
            return Err("La selección excede el límite de memoria de las capas.".into());
        }
        parte.nombre = format!("Recrear · Detalle {:02}", self.capas.len() + 1);
        let antes = self.componer(None);
        let original = std::mem::replace(&mut self.capas[i], resto);
        self.capas.insert(i + 1, parte);
        if self.componer(None) != antes {
            self.capas.remove(i + 1);
            self.capas[i] = original;
            return Err("Se canceló el corte porque alteraba la imagen.".into());
        }
        Ok(())
    }

    // Una única regla para orden, recorte y alfa efectivo en la vista y el PSD.
    fn recorrer(&self, solo: Option<usize>, mut visitar: impl FnMut(usize, usize, [u8; 3], u32)) {
        for (i, c) in self.capas.iter().enumerate() {
            if !solo.map_or(c.visible, |k| k == i) || c.opacidad == 0 {
                continue;
            }
            let [x, y] = c.posicion;
            let izquierda = (-x).max(0) as usize;
            let derecha = (self.w as i32 - x).clamp(0, c.w as i32) as usize;
            if izquierda >= derecha {
                continue;
            }
            for v in (-y).max(0) as usize..(self.h as i32 - y).clamp(0, c.h as i32) as usize {
                let fila = (v as i32 + y) as usize * self.w;
                for u in izquierda..derecha {
                    let a = 4 * (v * c.w + u);
                    let p = &c.pixeles[a..a + 4];
                    if p[3] == 0 {
                        continue;
                    }
                    let alfa = (u32::from(p[3]) * u32::from(c.opacidad) + 127) / 255;
                    if alfa > 0 {
                        visitar(
                            i,
                            fila + (u as i32 + x) as usize,
                            c.tinta.unwrap_or([p[0], p[1], p[2]]),
                            alfa,
                        );
                    }
                }
            }
        }
    }

    pub(crate) fn propietarios(&self, solo: Option<usize>) -> Vec<u8> {
        let mut out = vec![0; self.w * self.h];
        self.recorrer(solo, |i, j, _, _| out[j] = (i + 1) as u8);
        out
    }

    pub fn componer(&self, solo: Option<usize>) -> Vec<u8> {
        let mut out = vec![0u8; self.w * self.h * 4];
        self.recorrer(solo, |_, j, rgb, alfa| {
            let q = &mut out[4 * j..4 * j + 4];
            if alfa == 255 || q[3] == 0 {
                q[..3].copy_from_slice(&rgb);
                q[3] = alfa as u8;
            } else {
                let resto = u32::from(q[3]) * (255 - alfa);
                let den = alfa * 255 + resto;
                for k in 0..3 {
                    q[k] = ((u32::from(rgb[k]) * alfa * 255 + u32::from(q[k]) * resto + den / 2)
                        / den) as u8;
                }
                q[3] = ((den + 127) / 255) as u8;
            }
        });
        out
    }

    pub fn exportar_psd(&self) -> Result<Vec<u8>, String> {
        let area: usize = self.capas.iter().map(|c| c.w * c.h).sum();
        if self.capas.is_empty() || self.capas.len() > MAX_CAPAS || area > MAX_CAJAS {
            return Err("Revisa el número de capas y el tamaño de sus máscaras.".into());
        }
        let compuesto = self.componer(None);
        let pixeles: Vec<_> = self.capas.iter().map(Capa::aplicada).collect();
        let capas: Vec<_> = self
            .capas
            .iter()
            .zip(&pixeles)
            .map(|(c, p)| psd_capas::CapaPsd {
                nombre: &c.nombre,
                x: c.posicion[0],
                y: c.posicion[1],
                w: c.w,
                h: c.h,
                rgba: p.as_ref(),
                visible: c.visible,
                opacidad: c.opacidad,
            })
            .collect();
        let datos = psd_capas::codificar(self.w, self.h, &capas, &compuesto)?;
        let control = psd_capas::leer_propio(&datos, self.w, self.h)?
            .ok_or("El PSD no conservó sus capas.")?;
        if control.len() != capas.len()
            || control.iter().zip(&capas).any(|(a, b)| {
                (a.x, a.y, a.w, a.h, a.visible, a.opacidad)
                    != (b.x, b.y, b.w, b.h, b.visible, b.opacidad)
                    || a.rgba != b.rgba
            })
        {
            return Err(
                "La verificación de las capas PSD detectó diferencias. No se creó la copia.".into(),
            );
        }
        Ok(datos)
    }
}

pub fn guardar_por_capas(
    entrada: &Path,
    salida: &Path,
    cuantas: usize,
    pagina: usize,
) -> Result<(), String> {
    guardar_con_modo(entrada, salida, cuantas, pagina, true)
}

pub fn guardar_con_modo(
    entrada: &Path,
    salida: &Path,
    cuantas: usize,
    pagina: usize,
    objetos: bool,
) -> Result<(), String> {
    guardar_metodo(entrada, salida, cuantas, pagina, if objetos { Metodo::Objetos } else { Metodo::Regiones })
}

pub fn guardar_solapes(entrada: &Path, salida: &Path, cuantas: usize, pagina: usize) -> Result<(), String> {
    guardar_metodo(entrada, salida, cuantas, pagina, Metodo::Solapes)
}

pub fn guardar_optico(entrada: &Path, salida: &Path, cuantas: usize, pagina: usize) -> Result<(), String> {
    guardar_metodo(entrada, salida, cuantas, pagina, Metodo::Optico)
}

fn guardar_metodo(entrada: &Path, salida: &Path, cuantas: usize, pagina: usize, metodo: Metodo) -> Result<(), String> {
    if !salida
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("psd"))
    {
        return Err("El archivo de salida debe ser PSD.".into());
    }
    let doc = trabajo::abrir_nivel(entrada, pagina, 1)?;
    if pagina != doc.pagina {
        return Err("Página fuera del documento.".into());
    }
    if !(1..=MAX_CAPAS).contains(&cuantas) {
        return Err("Elige de 1 a 64 capas.".into());
    }
    let plano = if let Some(p) = doc.capas_psd {
        p
    } else {
        Plano::nuevo_con_metodo(&doc, cuantas, metodo)?
    };
    nativa::guardar_copia(salida, &plano.exportar_psd()?)
}

/// Control cuantitativo. La salida se limita a contadores y huellas, sin
/// incluir los píxeles originales, los nombres de archivo ni las máscaras.
pub fn medir(entrada: &Path, salida: &Path, n: usize, pagina: usize) -> Result<(), String> {
    medir_con_metodo(entrada, salida, n, pagina, Metodo::Objetos, None)
}

pub fn medir_cruces(entrada: &Path, salida: &Path, n: usize, pagina: usize) -> Result<(), String> {
    medir_con_metodo(entrada, salida, n, pagina, Metodo::Cruces, None)
}

pub fn medir_solapes(entrada: &Path, salida: &Path, n: usize, pagina: usize) -> Result<(), String> {
    medir_con_metodo(entrada, salida, n, pagina, Metodo::Solapes, None)
}

pub fn medir_optico(entrada: &Path, salida: &Path, n: usize, pagina: usize) -> Result<(), String> {
    medir_con_metodo(entrada, salida, n, pagina, Metodo::Optico, None)
}

fn medir_con_metodo(
    entrada: &Path,
    salida: &Path,
    n: usize,
    pagina: usize,
    metodo: Metodo,
    referencia: Option<(&Path, Option<f64>)>,
) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    if !salida
        .extension()
        .is_some_and(|s| s.eq_ignore_ascii_case("json"))
    {
        return Err("La medición requiere una salida .json.".into());
    }
    let d = trabajo::abrir_nivel(entrada, pagina, 1)?;
    if pagina != d.pagina {
        return Err("Página fuera del documento.".into());
    }
    let p = Plano::nuevo_con_metodo(&d, n, metodo)?;
    drop(d);
    let mut huella = Sha256::new();
    // Cero representa el fondo transparente. Las capas ocupan 1..=64.
    let mut cobertura = vec![0u8; p.w * p.h];
    for (id, c) in p.capas.iter().enumerate() {
        for v in [c.posicion[0], c.posicion[1], c.w as i32, c.h as i32] {
            huella.update(v.to_be_bytes());
        }
        huella.update(c.pixeles.as_ref());
        for (i, q) in c.pixeles.chunks_exact(4).enumerate() {
            if q[3] == 0 {
                continue;
            }
            let x = c.posicion[0] as usize + i % c.w;
            let y = c.posicion[1] as usize + i / c.w;
            let etiqueta = &mut cobertura[y * p.w + x];
            *etiqueta = if *etiqueta == 0 {
                id as u8 + 1
            } else {
                u8::MAX
            };
        }
    }
    let huecos = cobertura
        .iter()
        .zip(p.referencia.chunks_exact(4))
        .filter(|(k, q)| **k == 0 && q[3] != 0)
        .count();
    let solapados = cobertura.iter().filter(|&&n| n == u8::MAX).count();
    let img = p.componer(None);
    let mut informe = serde_json::json!({
        "ancho":p.w,"alto":p.h,"capas":p.capas.len(),"regiones":p.regiones,"paso":p.paso,"metodo":p.metodo,
        "distintos":p.distintos(&img),"sin_cubrir":huecos,"solapados":solapados,
        "menor_area":p.capas.iter().map(|c|c.area).min(),
        "mayor_area":p.capas.iter().map(|c|c.area).max(),
        "sha256_rgba":format!("{:x}",Sha256::digest(&img)),
        "sha256_capas":format!("{:x}",huella.finalize())
    });
    if let Some((ruta, ppp)) = referencia {
        if huecos != 0 || solapados != 0 {
            return Err("No se puede puntuar una partición con huecos o solapamientos.".into());
        }
        let (w, h) = (p.w, p.h);
        drop(img);
        drop(p);
        comparar::evaluar(ruta, &cobertura, w, h)?.agregar_metricas(&mut informe, ppp);
    }
    nativa::guardar_copia(salida, informe.to_string().as_bytes())
}
