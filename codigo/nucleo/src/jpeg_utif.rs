//! Copia literal del decodificador JPEG que trae UTIF.js (`UTIF.JpegDecoder`, el `JpegImage` de
//! pdf.js minificado) para los TIFF con compresión 6 y 7. Reproduce lo que hace JavaScript:
//! leer fuera del búfer da `undefined` (0 en operaciones de bits), los `Int16Array` truncan al
//! guardar, los `Uint8ClampedArray` redondean a par y las escrituras fuera de rango se pierden.
//!
//! En esta copia de pdf.js `_util` no existe: cada aviso (`_util.warn`) lanza ReferenceError, así
//! que un marcador inesperado, un DNL o una longitud de bloque mal puesta acaban en error. Aquí
//! cualquier error es `Err(())`; la app solo distingue «abre» de «no abre».
//!
//! Única diferencia buscada: un JPEG con un factor de muestreo de 0 en todas las componentes hace
//! que la web entre en un bucle infinito; aquí falla.

use crate::formatos::u8_clamp;

pub type R<T> = Result<T, ()>;

const ZZ: [u8; 64] = [0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28, 35, 42, 49, 56,
    57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63];
/// Más de esto en un array tipado se trata como «Array buffer allocation failed».
const TOPE_ARRAY: f64 = 1_073_741_824.0;

#[inline] fn ti32(v: f64) -> i32 { if !v.is_finite() { return 0; } let t = v.trunc().rem_euclid(4294967296.0); (t as u64 as u32) as i32 }
#[inline] fn ti16(v: f64) -> i16 { ti32(v) as i16 }
/// `x >> k` de JavaScript con x entero exacto (|x| < 2^53).
#[inline] fn sr(x: i64, k: u32) -> i64 { ((x as i32) >> k) as i64 }
#[inline] fn sl(x: i64, k: u32) -> i64 { (x as i32).wrapping_shl(k) as i64 }
/// ToIndex de `new XArray(n)`: NaN da 0, negativo o enorme falla.
fn longitud(n: f64) -> R<usize> { let n = if n.is_nan() { 0.0 } else { n.trunc() }; if n < 0.0 || n > TOPE_ARRAY { return Err(()); } Ok(n as usize) }
#[inline] fn zz(d: f64) -> Option<f64> { if d >= 0.0 && d < 64.0 && d.fract() == 0.0 { Some(ZZ[d as usize] as f64) } else { None } }

/// Un elemento de un array de hijos del árbol de Huffman.
#[derive(Clone, Copy)]
enum Hueco { Nada, Valor(u8), Hijos(usize) }

struct Comp {
    h: f64, j: f64, t: Option<u8>, g: Option<usize>,
    dc: Option<usize>, ac: Option<usize>,
    a: Vec<i16>, c: f64, l: f64, m: f64,
}
impl Comp {
    #[inline] fn get(&self, i: Option<f64>) -> Option<i16> { match i { Some(i) if i >= 0.0 && i.fract() == 0.0 && (i as usize) < self.a.len() => Some(self.a[i as usize]), _ => None } }
    #[inline] fn set(&mut self, i: Option<f64>, v: f64) { if let Some(i) = i { if i >= 0.0 && i.fract() == 0.0 && (i as usize) < self.a.len() { self.a[i as usize] = ti16(v); } } }
}

struct Marco { s: f64, u: f64, prog: bool, v: f64, g: f64, b: Vec<usize>, cid: std::collections::HashMap<Option<u8>, usize>, p: f64, o: f64 }

/// Resultado de `findNextFileMarker`.
enum Marca { Ninguna, Valida(i64), Basura }

fn byte(a: &[u8], i: i64) -> Option<u8> { if i >= 0 && (i as usize) < a.len() { Some(a[i as usize]) } else { None } }
fn b0(a: &[u8], i: i64) -> i64 { byte(a, i).map(|v| v as i64).unwrap_or(0) }

/// findNextFileMarker(a, d, f = d)
fn sig_marca(a: &[u8], d: i64, f: i64) -> Marca {
    let e = a.len() as i64 - 1;
    let mut f = if f < d { f } else { d };
    if d >= e { return Marca::Ninguna; }
    let b = (b0(a, d) << 8) | b0(a, d + 1);
    if (65472..=65534).contains(&b) { return Marca::Valida(b); }
    let mut bb = (b0(a, f) << 8) | b0(a, f + 1);
    while !(65472..=65534).contains(&bb) { f += 1; if f >= e { return Marca::Ninguna; } bb = (b0(a, f) << 8) | b0(a, f + 1); }
    Marca::Basura
}

struct Arbol { arr: Vec<[Hueco; 2]> }
impl Arbol {
    fn nuevo_arr(&mut self) -> usize { self.arr.push([Hueco::Nada; 2]); self.arr.len() - 1 }
    fn pon(&mut self, arr: usize, idx: i64, v: Hueco) { if (0..2).contains(&idx) { self.arr[arr][idx as usize] = v; } }
    /// buildHuffmanTable(codeLengths, values): devuelve el array de hijos de la raíz.
    fn construir(&mut self, a: &[u8; 16], d: &[u8]) -> R<usize> {
        struct Nodo { arr: usize, index: i64 }
        let mut nodos: Vec<Nodo> = Vec::new();
        let nuevo = |s: &mut Arbol, nodos: &mut Vec<Nodo>| { let arr = s.nuevo_arr(); nodos.push(Nodo { arr, index: 0 }); nodos.len() - 1 };
        let mut k = 16usize; while k > 0 && a[k - 1] == 0 { k -= 1; }
        let mut e: Vec<usize> = Vec::new();
        let r0 = nuevo(self, &mut nodos); e.push(r0);
        let mut l: usize = r0;
        let mut f = 0usize;
        let val = |f: usize| -> Hueco { match d.get(f) { Some(&v) => Hueco::Valor(v), None => Hueco::Nada } };
        for b in 0..k {
            for _ in 0..a[b] {
                l = e.pop().ok_or(())?;
                self.pon(nodos[l].arr, nodos[l].index, val(f));
                while 0 < nodos[l].index { l = e.pop().ok_or(())?; }
                nodos[l].index += 1;
                e.push(l);
                while e.len() <= b {
                    let r = nuevo(self, &mut nodos); e.push(r);
                    let ra = nodos[r].arr; self.pon(nodos[l].arr, nodos[l].index, Hueco::Hijos(ra)); l = r;
                }
                f += 1;
            }
            if b + 1 < k {
                let r = nuevo(self, &mut nodos); e.push(r);
                let ra = nodos[r].arr; self.pon(nodos[l].arr, nodos[l].index, Hueco::Hijos(ra)); l = r;
            }
        }
        Ok(nodos[r0].arr)
    }
}

/// decodeScan: estado del lector de bits y de las bandas progresivas.
struct Escaneo<'a> {
    a: &'a [u8], d: i64, z: i64, x: u32, eob: i64, est: u8, q: f64,
    ini: f64, fin: f64, r: u32, arbol: &'a Arbol,
}
impl<'a> Escaneo<'a> {
    fn bit(&mut self) -> R<i64> {
        if self.x > 0 { self.x -= 1; return Ok((self.z >> self.x) & 1); }
        let z = byte(self.a, self.d); self.d += 1;
        self.z = z.map(|v| v as i64).unwrap_or(0);
        if z == Some(255) {
            let c = byte(self.a, self.d); self.d += 1;
            if let Some(c) = c { if c != 0 { return Err(()); } }
        }
        self.x = 7;
        Ok(self.z >> 7)
    }
    fn huff(&mut self, t: Option<usize>) -> R<u8> {
        // a = a[n()]: n() se evalúa antes de mirar si la tabla existe
        let mut arr = t;
        loop {
            let b = self.bit()?;
            let a = arr.ok_or(())?;
            match self.arbol.arr[a][b as usize] { Hueco::Valor(v) => return Ok(v), Hueco::Hijos(h) => arr = Some(h), Hueco::Nada => return Err(()) }
        }
    }
    fn recibir(&mut self, mut a: i64) -> R<i32> { let mut c: i32 = 0; while 0 < a { c = c.wrapping_shl(1) | self.bit()? as i32; a -= 1; } Ok(c) }
    fn extender(&mut self, a: i64) -> R<f64> {
        if a == 1 { return Ok(if self.bit()? == 1 { 1.0 } else { -1.0 }); }
        let c = self.recibir(a)?;
        let umbral = 1i32.wrapping_shl(((a - 1) as u32) & 31);
        Ok(if c >= umbral { c as f64 } else { c as f64 + (-1i32).wrapping_shl((a as u32) & 31) as f64 + 1.0 })
    }
    fn base(&mut self, cp: &mut Comp, b: f64) -> R<()> {
        let t = self.huff(cp.dc)?;
        let d = if t == 0 { 0.0 } else { self.extender(t as i64)? };
        cp.m += d; let m = cp.m; cp.set(Some(b), m);
        let mut d: f64 = 1.0;
        while d < 64.0 {
            let hh = self.huff(cp.ac)? as i64; let k = hh & 15; let h = hh >> 4;
            if k == 0 { if h < 15 { break; } d += 16.0; }
            else { d += h as f64; let idx = zz(d).map(|z| b + z); let v = self.extender(k)?; cp.set(idx, v); d += 1.0; }
        }
        Ok(())
    }
    fn dc_primero(&mut self, cp: &mut Comp, d: f64) -> R<()> {
        let t = self.huff(cp.dc)?;
        let b = if t == 0 { 0.0 } else { (ti32(self.extender(t as i64)?).wrapping_shl(self.r)) as f64 };
        cp.m += b; let m = cp.m; cp.set(Some(d), m); Ok(())
    }
    fn dc_siguiente(&mut self, cp: &mut Comp, c: f64) -> R<()> {
        let cur = cp.get(Some(c)).map(|v| v as i32).unwrap_or(0);
        let n = self.bit()? as i32;
        cp.set(Some(c), (cur | n.wrapping_shl(self.r)) as f64); Ok(())
    }
    fn ac_primero(&mut self, cp: &mut Comp, b: f64) -> R<()> {
        if 0 < self.eob { self.eob -= 1; return Ok(()); }
        let mut d = self.ini;
        while d <= self.fin {
            let ee = self.huff(cp.ac)? as i64; let f = ee & 15; let e = ee >> 4;
            if f == 0 { if e < 15 { self.eob = self.recibir(e)? as i64 + (1i64 << e) - 1; break; } d += 16.0; }
            else { d += e as f64; let idx = zz(d).map(|z| b + z); let v = self.extender(f)? * (1i64 << self.r) as f64; cp.set(idx, v); d += 1.0; }
        }
        Ok(())
    }
    fn ac_siguiente(&mut self, cp: &mut Comp, d: f64) -> R<()> {
        let mut b = self.ini; let mut e: i64 = 0;
        while b <= self.fin {
            let fi = zz(b).map(|z| d + z);
            let cur = cp.get(fi);
            let l: f64 = if matches!(cur, Some(v) if v < 0) { -1.0 } else { 1.0 };
            let vivo = matches!(cur, Some(v) if v != 0);
            match self.est {
                0 => {
                    let ee = self.huff(cp.ac)? as i64; let f = ee & 15; e = ee >> 4;
                    if f == 0 { if e < 15 { self.eob = self.recibir(e)? as i64 + (1i64 << e); self.est = 4; } else { e = 16; self.est = 1; } }
                    else { if f != 1 { return Err(()); } self.q = self.extender(f)?; self.est = if e != 0 { 2 } else { 3 }; }
                    continue;
                }
                1 | 2 => {
                    if vivo { let n = self.bit()?; cp.set(fi, cur.unwrap() as f64 + l * (sl(n, self.r)) as f64); }
                    else { e -= 1; if e == 0 { self.est = if self.est == 2 { 3 } else { 0 }; } }
                }
                3 => {
                    if vivo { let n = self.bit()?; cp.set(fi, cur.unwrap() as f64 + l * (sl(n, self.r)) as f64); }
                    else { cp.set(fi, (ti32(self.q).wrapping_shl(self.r)) as f64); self.est = 0; }
                }
                _ => { if vivo { let n = self.bit()?; cp.set(fi, cur.unwrap() as f64 + l * (sl(n, self.r)) as f64); } }
            }
            b += 1.0;
        }
        if self.est == 4 { self.eob -= 1; if self.eob == 0 { self.est = 0; } }
        Ok(())
    }
}

/// decodeScan(data, offset, frame, components, resetInterval, spectralStart, spectralEnd, successivePrev, successive)
#[allow(clippy::too_many_arguments)]
fn escanear(a: &[u8], d0: i64, fr: &Marco, comps: &mut [Comp], e: &[usize], intervalo: f64, ini: f64, fin: f64, l: i64, r: i64, arbol: &Arbol) -> R<i64> {
    let mut s = Escaneo { a, d: d0, z: 0, x: 0, eob: 0, est: 0, q: 0.0, ini, fin, r: (r as u32) & 31, arbol };
    let tipo = if fr.prog { if ini == 0.0 { if l == 0 { 1 } else { 2 } } else if l == 0 { 3 } else { 4 } } else { 0 };
    let k = e.len();
    let u = fr.p;
    let o = if k == 1 { comps[e[0]].c * comps[e[0]].l } else { u * fr.o };
    // la web se queda en un bucle sin fin
    if o.is_infinite() && o > 0.0 { return Err(()); }
    let mut g: f64 = 0.0;
    let paso = |s: &mut Escaneo, cp: &mut Comp, off: f64| -> R<()> {
        match tipo { 0 => s.base(cp, off), 1 => s.dc_primero(cp, off), 2 => s.dc_siguiente(cp, off), 3 => s.ac_primero(cp, off), _ => s.ac_siguiente(cp, off) }
    };
    while g < o {
        let uu = if intervalo != 0.0 && !intervalo.is_nan() { (o - g).min(intervalo) } else { o };
        for &ci in e { comps[ci].m = 0.0; }
        s.eob = 0;
        if k == 1 {
            let ci = e[0];
            let mut i = 0.0;
            while i < uu {
                let y = &comps[ci];
                let off = 64.0 * ((y.c + 1.0) * (ti32(g / y.c) as f64) + g % y.c);
                paso(&mut s, &mut comps[ci], off)?; g += 1.0; i += 1.0;
            }
        } else {
            let mut i = 0.0;
            while i < uu {
                for &ci in e {
                    let (sh, tj) = (comps[ci].h, comps[ci].j);
                    let mut ll = 0.0;
                    while ll < tj {
                        let mut mm = 0.0;
                        while mm < sh {
                            let y = &comps[ci];
                            let off = 64.0 * ((y.c + 1.0) * ((ti32(g / u) as f64) * y.j + ll) + (g % u * y.h + mm));
                            paso(&mut s, &mut comps[ci], off)?; mm += 1.0;
                        }
                        ll += 1.0;
                    }
                }
                g += 1.0; i += 1.0;
            }
        }
        s.x = 0;
        match sig_marca(a, s.d, s.d) {
            Marca::Basura | Marca::Ninguna => return Err(()),
            Marca::Valida(y) => { if y <= 65280 { return Err(()); } if (65488..=65495).contains(&y) { s.d += 2; } else { break; } }
        }
    }
    if let Marca::Basura = sig_marca(a, s.d, s.d) { return Err(()); }
    Ok(s.d - d0)
}

/// quantizeAndInverse: de coeficientes a píxeles, en el propio array de la componente.
fn idct(cp: &mut Comp, tablas: &[Option<[u16; 64]>]) -> R<()> {
    let (f, e) = (cp.c, cp.l);
    let mut r = [0i16; 64];
    let mut bb = 0.0;
    while bb < e {
        let mut kk = 0.0;
        while kk < f {
            let l = (64.0 * ((cp.c + 1.0) * bb + kk)) as usize;
            let n = match cp.g { Some(i) => tablas[i].ok_or(())?, None => return Err(()) };
            let q = &mut cp.a;
            let g = |q: &Vec<i16>, i: usize| -> i64 { q.get(i).map(|&v| v as i64).unwrap_or(0) };
            let mut h = 0;
            while h < 64 {
                let mut c = g(q, l + h); let mut cc = g(q, l + h + 1); let mut w = g(q, l + h + 2); let mut p = g(q, l + h + 3);
                let mut m = g(q, l + h + 4); let mut t = g(q, l + h + 5); let mut gg = g(q, l + h + 6); let mut u = g(q, l + h + 7);
                c *= n[h] as i64;
                if 0 == (cc | w | p | m | t | gg | u) {
                    c = sr(5793 * c + 512, 10);
                    for i in 0..8 { r[h + i] = c as i16; }
                } else {
                    cc *= n[h + 1] as i64; w *= n[h + 2] as i64; p *= n[h + 3] as i64; m *= n[h + 4] as i64; t *= n[h + 5] as i64; gg *= n[h + 6] as i64; u *= n[h + 7] as i64;
                    let mut v = sr(5793 * c + 128, 8); let mut z = sr(5793 * m + 128, 8); let mut x = w; let mut a = gg;
                    m = sr(2896 * (cc - u) + 128, 8); u = sr(2896 * (cc + u) + 128, 8);
                    p = sl(p, 4); t = sl(t, 4);
                    v = sr(v + z + 1, 1); z = v - z;
                    c = sr(3784 * x + 1567 * a + 128, 8); x = sr(1567 * x - 3784 * a + 128, 8); a = c;
                    m = sr(m + t + 1, 1); t = m - t;
                    u = sr(u + p + 1, 1); p = u - p;
                    v = sr(v + a + 1, 1); a = v - a;
                    z = sr(z + x + 1, 1); x = z - x;
                    c = sr(2276 * m + 3406 * u + 2048, 12); m = sr(3406 * m - 2276 * u + 2048, 12); u = c;
                    c = sr(799 * p + 4017 * t + 2048, 12); p = sr(4017 * p - 799 * t + 2048, 12); t = c;
                    r[h] = (v + u) as i16; r[h + 7] = (v - u) as i16; r[h + 1] = (z + t) as i16; r[h + 6] = (z - t) as i16;
                    r[h + 2] = (x + p) as i16; r[h + 5] = (x - p) as i16; r[h + 3] = (a + m) as i16; r[h + 4] = (a - m) as i16;
                }
                h += 8;
            }
            let pon = |q: &mut Vec<i16>, i: usize, v: i64| { if i < q.len() { q[i] = v as i16; } };
            let cl = |c: i64| -> i64 { if 16 > c { 0 } else if 4080 <= c { 255 } else { sr(c, 4) } };
            for n0 in 0..8 {
                let mut c = r[n0] as i64; let mut cc = r[n0 + 8] as i64; let mut w = r[n0 + 16] as i64; let mut p = r[n0 + 24] as i64;
                let mut m = r[n0 + 32] as i64; let mut t = r[n0 + 40] as i64; let mut gg = r[n0 + 48] as i64; let mut u = r[n0 + 56] as i64;
                if 0 == (cc | w | p | m | t | gg | u) {
                    c = sr(5793 * c + 8192, 14);
                    c = if -2040 > c { 0 } else if 2024 <= c { 255 } else { sr(c + 2056, 4) };
                    for i in 0..8 { pon(q, l + n0 + 8 * i, c); }
                } else {
                    let mut v = sr(5793 * c + 2048, 12); let mut z = sr(5793 * m + 2048, 12); let mut x = w; let mut a = gg;
                    m = sr(2896 * (cc - u) + 2048, 12); u = sr(2896 * (cc + u) + 2048, 12);
                    v = sr(v + z + 1, 1) + 4112; z = v - z;
                    c = sr(3784 * x + 1567 * a + 2048, 12); x = sr(1567 * x - 3784 * a + 2048, 12); a = c;
                    m = sr(m + t + 1, 1); t = m - t;
                    u = sr(u + p + 1, 1); p = u - p;
                    v = sr(v + a + 1, 1); a = v - a;
                    z = sr(z + x + 1, 1); x = z - x;
                    c = sr(2276 * m + 3406 * u + 2048, 12); m = sr(3406 * m - 2276 * u + 2048, 12); u = c;
                    c = sr(799 * p + 4017 * t + 2048, 12); p = sr(4017 * p - 799 * t + 2048, 12); t = c;
                    c = v + u; u = v - u; cc = z + t; gg = z - t; w = x + p; t = x - p; p = a + m; m = a - m;
                    pon(q, l + n0, cl(c)); pon(q, l + n0 + 8, cl(cc)); pon(q, l + n0 + 16, cl(w)); pon(q, l + n0 + 24, cl(p));
                    pon(q, l + n0 + 32, cl(m)); pon(q, l + n0 + 40, cl(t)); pon(q, l + n0 + 48, cl(gg)); pon(q, l + n0 + 56, cl(u));
                }
            }
            kk += 1.0;
        }
        bb += 1.0;
    }
    Ok(())
}

/// El JPEG decodificado: `getData(width, height)` de la web (sin forzar RGB).
pub struct Jpeg { pub ancho: f64, pub alto: f64, pub datos: Vec<u8> }

/// `new UTIF.JpegDecoder()`, `parse(buff)` y `getData(parser.width, parser.height)`.
pub fn decodificar(a: &[u8]) -> R<Jpeg> {
    let mut k: i64 = 0;
    let rd = |k: &mut i64| -> i64 { let v = (b0(a, *k) << 8) | b0(a, *k + 1); *k += 2; v };
    let mut adobe: Option<Option<u8>> = None;
    let mut tq: Vec<Option<[u16; 64]>> = vec![None; 16];
    let mut tac: [Option<usize>; 16] = [None; 16];
    let mut tdc: [Option<usize>; 16] = [None; 16];
    let mut arbol = Arbol { arr: Vec::new() };
    let mut fr: Option<Marco> = None;
    let mut comps: Vec<Comp> = Vec::new();
    let mut intervalo: f64 = f64::NAN; // var u: undefined
    let mut h = rd(&mut k);
    if h != 65496 { return Err(()); }
    h = rd(&mut k);
    while h != 65497 {
        match h {
            65504..=65519 | 65534 => {
                // readDataBlock
                let len = rd(&mut k); let b = k + len - 2;
                let fin = match sig_marca(a, b, k) { Marca::Basura => return Err(()), _ => b };
                let ini = (k.max(0) as usize).min(a.len()); let fin = (fin.max(0) as usize).min(a.len()).max(ini);
                let c = &a[ini..fin]; k += (fin - ini) as i64;
                if h == 65518 && c.len() >= 5 && &c[..5] == b"Adobe" { adobe = Some(c.get(11).copied()); }
            }
            65499 => {
                let fin = rd(&mut k) + k - 2;
                while k < fin {
                    let w = b0(a, k); k += 1;
                    let mut p = [0u16; 64];
                    if w >> 4 == 0 { for c in 0..64 { p[ZZ[c] as usize] = b0(a, k) as u16; k += 1; } }
                    else if w >> 4 == 1 { for c in 0..64 { p[ZZ[c] as usize] = rd(&mut k) as u16; } }
                    else { return Err(()); }
                    tq[(w & 15) as usize] = Some(p);
                }
            }
            65472..=65474 => {
                if fr.is_some() { return Err(()); }
                rd(&mut k);
                let prog = h == 65474;
                k += 1; // precision
                let g = rd(&mut k) as f64; let v = rd(&mut k) as f64;
                let n = b0(a, k); k += 1;
                let (mut s, mut u) = (0.0f64, 0.0f64);
                let mut lista = Vec::new(); let mut cid = std::collections::HashMap::new();
                for _ in 0..n {
                    let id = byte(a, k); let t = (b0(a, k + 1) >> 4) as f64; let hh = (b0(a, k + 1) & 15) as f64;
                    if s < t { s = t; } if u < hh { u = hh; }
                    comps.push(Comp { h: t, j: hh, t: byte(a, k + 2), g: None, dc: None, ac: None, a: Vec::new(), c: 0.0, l: 0.0, m: 0.0 });
                    lista.push(comps.len() - 1); cid.insert(id, comps.len() - 1);
                    k += 3;
                }
                // prepareComponents
                let pl = (v / 8.0 / s).ceil(); let pc = (g / 8.0 / u).ceil();
                for &ci in &lista {
                    let cp = &mut comps[ci];
                    let e = ((v / 8.0).ceil() * cp.h / s).ceil(); let f = ((g / 8.0).ceil() * cp.j / u).ceil();
                    cp.a = vec![0i16; longitud(64.0 * pc * cp.j * (pl * cp.h + 1.0))?];
                    cp.c = e; cp.l = f;
                }
                fr = Some(Marco { s, u, prog, v, g, b: lista, cid, p: pl, o: pc });
            }
            65476 => {
                let g = rd(&mut k); let mut hh = 2;
                while hh < g {
                    let w = b0(a, k); k += 1;
                    // t += p[c] = a[k]: el valor de la asignación es a[k]; fuera del búfer, undefined y t = NaN
                    let mut p = [0u8; 16]; let mut t = 0usize; let mut t_nan = false;
                    for c in 0..16 { match byte(a, k) { Some(v) => { p[c] = v; t += v as usize; } None => t_nan = true } k += 1; }
                    let t = if t_nan { 0 } else { t };
                    let mut vals = vec![0u8; t];
                    for c in 0..t { vals[c] = b0(a, k) as u8; k += 1; }
                    if t_nan { hh = i64::MAX; } else { hh += 17 + t as i64; }
                    let raiz = arbol.construir(&p, &vals)?;
                    if w >> 4 == 0 { tdc[(w & 15) as usize] = Some(raiz); } else { tac[(w & 15) as usize] = Some(raiz); }
                }
            }
            65501 => { rd(&mut k); intervalo = rd(&mut k) as f64; }
            65498 => {
                rd(&mut k);
                let w = b0(a, k); k += 1;
                let f = fr.as_ref().ok_or(())?;
                let mut lista = Vec::new();
                for _ in 0..w {
                    let ci = *f.cid.get(&byte(a, k)).ok_or(())?; k += 1;
                    let p = b0(a, k); k += 1;
                    comps[ci].dc = tdc[((p >> 4) & 15) as usize]; comps[ci].ac = tac[(p & 15) as usize];
                    lista.push(ci);
                }
                let ini = byte(a, k).map(|v| v as f64).unwrap_or(f64::NAN); k += 1;
                let fin = byte(a, k).map(|v| v as f64).unwrap_or(f64::NAN); k += 1;
                let p = b0(a, k); k += 1;
                let z = escanear(a, k, f, &mut comps, &lista, intervalo, ini, fin, p >> 4, p & 15, &arbol)?;
                k += z;
            }
            65500 => { k += 4; }
            65535 => { if byte(a, k) != Some(255) { k -= 1; } }
            _ => {
                if byte(a, k - 3) == Some(255) && matches!(byte(a, k - 2), Some(192..=254)) { k -= 3; }
                else { return Err(()); }
            }
        }
        h = rd(&mut k);
    }
    let f = fr.ok_or(())?;
    // componentes: quantización e IDCT
    let mut salida = Vec::new();
    for &ci in &f.b {
        if let Some(t) = comps[ci].t { if tq.get(t as usize).map(|x| x.is_some()).unwrap_or(false) { comps[ci].g = Some(t as usize); } }
        idct(&mut comps[ci], &tq)?;
        salida.push((ci, comps[ci].h / f.s, comps[ci].j / f.u));
    }
    let ncomp = salida.len();
    if 4 < ncomp { return Err(()); }
    // getLinearizedBlockData(width, height)
    let (an, al) = (f.v, f.g);
    let fx = f.v / an; let fy = f.g / al;
    let total = longitud(an * al * ncomp as f64)?;
    let mut r = vec![0u8; total];
    let mut n = vec![0u32; longitud(an)?];
    for (g, &(ci, uu, vv)) in salida.iter().enumerate() {
        let cp = &comps[ci];
        let hx = uu * fx; let cy = vv * fy;
        let mut c = g;
        let w = &cp.a;
        let p = ti32(cp.c + 1.0).wrapping_shl(3);
        for b in 0..n.len() { let q = ti32(b as f64 * hx); n[b] = ((q & -8).wrapping_shl(3) | (q & 7)) as u32; }
        let mut hh = 0.0;
        while hh < al {
            let q = ti32(hh * cy);
            let q = ti32(p as f64 * (q & -8) as f64) | (q & 7).wrapping_shl(3);
            for b in 0..n.len() {
                let i = q as f64 + n[b] as f64;
                let v = if i >= 0.0 && (i as usize) < w.len() { w[i as usize] as f64 } else { f64::NAN };
                if c < r.len() { r[c] = u8_clamp(v); }
                c += ncomp;
            }
            hh += 1.0;
        }
    }
    let transforma = match adobe { Some(t) => t.map(|v| v != 0).unwrap_or(false), None => ncomp == 3 };
    if ncomp == 3 && transforma {
        let mut b = 0;
        while b < r.len() {
            let d = r[b] as f64; let ff = r[b + 1] as f64; let e = r[b + 2] as f64;
            r[b] = u8_clamp(d - 179.456 + 1.402 * e);
            r[b + 1] = u8_clamp(d + 135.459 - 0.344 * ff - 0.714 * e);
            r[b + 2] = u8_clamp(d - 226.816 + 1.772 * ff);
            b += 3;
        }
    } else if ncomp == 4 && transforma {
        let mut b = 0;
        while b < r.len() {
            let d = r[b] as f64; let ff = r[b + 1] as f64; let e = r[b + 2] as f64;
            r[b] = u8_clamp(434.456 - d - 1.402 * e);
            r[b + 1] = u8_clamp(119.541 - d + 0.344 * ff + 0.714 * e);
            r[b + 2] = u8_clamp(481.816 - d - 1.772 * ff);
            b += 4;
        }
    }
    Ok(Jpeg { ancho: f.v, alto: f.g, datos: r })
}
