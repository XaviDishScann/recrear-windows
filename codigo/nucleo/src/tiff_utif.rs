//! Fase 6: TIFF como lo abre la app web, que lo decodifica con UTIF.js (Chrome no sabe abrir TIFF) en `tiffOpen`.
//! Port literal de UTIF.decode, UTIF.decodeImage, los decompresores (sin compresión, CCITT G3 y G4, LZW, Deflate de pako,
//! PackBits y Thunderscan), el predictor, el cambio de orden de bytes y UTIF.toRGBA8, con las reglas de JavaScript donde
//! importan: un byte fuera del búfer se lee como `undefined` (0 en los desplazamientos, NaN en las sumas), una escritura
//! fuera de un Uint8Array no hace nada y lo que se guarda en él pasa por ToUint8 (módulo 256, NaN = 0).
//! El JPEG dentro de TIFF (compresiones 6 y 7) va con la copia del decodificador de UTIF.js (`jpeg_utif`). El JPEG sin
//! pérdida de los DNG (fotométrica 32803 o 34892) y los RAW de cámara aún no están: se devuelve Err y la app lo dice.
//! Diferencia a propósito: donde UTIF.js se quedaría en un bucle sin fin (un LZW cortado sin código de fin), aquí se para
//! y el archivo no se abre.
use std::borrow::Cow;
use std::collections::HashMap;

/// ToUint8 de JavaScript (lo que guarda un Uint8Array).
#[inline] fn tu8(v: f64) -> u8 { if !v.is_finite() { return 0; } let t = v.trunc(); (t.rem_euclid(256.0)) as u8 }
/// ToInt32 de JavaScript.
#[inline] fn ti32(v: f64) -> i32 { if !v.is_finite() { return 0; } let t = v.trunc().rem_euclid(4294967296.0); (t as u64 as u32) as i32 }
#[inline] fn tu32(v: f64) -> u32 { ti32(v) as u32 }

/// Un Uint8Array de JavaScript: leer fuera da None (undefined), escribir fuera no hace nada.
struct U8<'a> { d: &'a mut [u8] }
impl U8<'_> {
    #[inline] fn get(&self, i: f64) -> Option<u8> { if i >= 0.0 && i.fract() == 0.0 && (i as usize) < self.d.len() { Some(self.d[i as usize]) } else { None } }
    #[inline] fn set(&mut self, i: f64, v: f64) { if i >= 0.0 && i.fract() == 0.0 && (i as usize) < self.d.len() { self.d[i as usize] = tu8(v); } }
}
#[inline] fn gb(d: &[u8], i: f64) -> Option<u8> { if i >= 0.0 && i.fract() == 0.0 && (i as usize) < d.len() { Some(d[i as usize]) } else { None } }
/// undefined en una operación de bits es 0; en una suma, NaN.
#[inline] fn b0(v: Option<u8>) -> i32 { v.map(|x| x as i32).unwrap_or(0) }
#[inline] fn fnan(v: Option<u8>) -> f64 { v.map(|x| x as f64).unwrap_or(f64::NAN) }

#[derive(Debug)] pub struct Error(pub &'static str);
type R<T> = Result<T, Error>;
const MAL: Error = Error("tiff");

/// El valor de una etiqueta: un Uint8Array (tipos 1, 7 y 2 con byte ≥ 128), una cadena (tipo 2) o números.
#[derive(Clone, Debug)]
enum Val { Bytes(usize, usize), Ascii(String), Num(Vec<f64>) }
impl Val {
    fn len(&self) -> usize { match self { Val::Bytes(_, n) => *n, Val::Ascii(_) => 1, Val::Num(v) => v.len() } }
    /// arr[i] como número de JavaScript (None = undefined). Una cadena da NaN salvo que sea un número.
    fn at(&self, data: &[u8], i: usize) -> Option<f64> {
        match self { Val::Bytes(o, n) => if i < *n { Some(data[o + i] as f64) } else { None },
            Val::Ascii(s) => if i == 0 { Some(js_num_str(s)) } else { None }, Val::Num(v) => v.get(i).copied() }
    }
}
fn js_num_str(s: &str) -> f64 { let t = s.trim_matches(|c: char| c.is_whitespace() || c == '\u{FEFF}'); if t.is_empty() { 0.0 } else { t.parse::<f64>().unwrap_or(f64::NAN) } }

#[derive(Default, Debug)]
struct Ifd { t: HashMap<u32, Val> }
impl Ifd {
    fn n(&self, data: &[u8], tag: u32, i: usize) -> Option<f64> { self.t.get(&tag).and_then(|v| v.at(data, i)) }
    fn has(&self, tag: u32) -> bool { self.t.contains_key(&tag) }
    /// `img["tX"] ? img["tX"][0] : defecto`: si la etiqueta está pero vacía, undefined (NaN en las cuentas).
    fn o(&self, data: &[u8], tag: u32, defecto: f64) -> f64 { match self.t.get(&tag) { Some(v) => jn(v.at(data, 0)), None => defecto } }
}
/// Math.min de JavaScript: NaN si alguno lo es (f64::min se queda con el otro).
#[inline] fn jmin(a: f64, b: f64) -> f64 { if a.is_nan() || b.is_nan() { f64::NAN } else { a.min(b) } }

struct Bin { le: bool }
impl Bin {
    fn u16(&self, d: &[u8], p: f64) -> f64 { let (a, b) = (b0(gb(d, p)), b0(gb(d, p + 1.0))); (if self.le { (b << 8) | a } else { (a << 8) | b }) as f64 }
    fn bytes4(&self, d: &[u8], p: f64) -> [u8; 4] { let g = |k: f64| gb(d, p + k).unwrap_or(0); if self.le { [g(0.0), g(1.0), g(2.0), g(3.0)] } else { [g(3.0), g(2.0), g(1.0), g(0.0)] } }
    fn u32(&self, d: &[u8], p: f64) -> f64 { u32::from_le_bytes(self.bytes4(d, p)) as f64 }
    fn i32(&self, d: &[u8], p: f64) -> f64 { i32::from_le_bytes(self.bytes4(d, p)) as f64 }
    fn i16(&self, d: &[u8], p: f64) -> f64 { let g = |k: f64| gb(d, p + k).unwrap_or(0); (if self.le { i16::from_le_bytes([g(0.0), g(1.0)]) } else { i16::from_le_bytes([g(1.0), g(0.0)]) }) as f64 }
    fn f32(&self, d: &[u8], p: f64) -> f64 { f32::from_le_bytes(self.bytes4(d, p)) as f64 }
    fn f64(&self, d: &[u8], p: f64) -> f64 { let g = |k: f64| gb(d, p + k).unwrap_or(0); let mut a = [0u8; 8]; for i in 0..8 { a[i] = if self.le { g(i as f64) } else { g(7.0 - i as f64) }; } f64::from_le_bytes(a) }
    /// readUint sobre un arreglo de números (ToUint8 de cada uno), como hace UTIF con la etiqueta 50740.
    fn u32_arr(&self, data: &[u8], v: &Val) -> f64 { let g = |k: usize| v.at(data, k).map(tu8).unwrap_or(0); let a = [g(0), g(1), g(2), g(3)]; (if self.le { u32::from_le_bytes(a) } else { u32::from_be_bytes(a) }) as f64 }
}

/// Más de esto se trata como que la página se colgaría o se quedaría sin memoria: no se abre.
const TOPE_NUM: f64 = 50_000_000.0;
const TOPE_IFD: usize = 100_000;
const TOPE_PROF: usize = 2_000;

fn read_ifd(bin: &Bin, data: &[u8], mut offset: f64, ifds: &mut Vec<Ifd>, depth: usize, cuenta: &mut usize) -> R<f64> {
    if depth > TOPE_PROF { return Err(MAL); }
    *cuenta += 1; if *cuenta > TOPE_IFD { return Err(MAL); }
    let cnt = bin.u16(data, offset); offset += 2.0;
    let mut ifd = Ifd::default();
    let mut i = 0.0;
    while i < cnt {
        let tag = bin.u16(data, offset) as u32; offset += 2.0;
        let typ = bin.u16(data, offset) as u32; offset += 2.0;
        let num = bin.u32(data, offset); offset += 4.0;
        let voff = bin.u32(data, offset); offset += 4.0;
        let mut arr = Val::Num(Vec::new());
        // new Uint8Array(data.buffer, o, n): RangeError si no cabe
        let vista = |o: f64, n: f64| -> R<Val> { if n < 0.0 || o + n > data.len() as f64 { Err(MAL) } else { Ok(Val::Bytes(o as usize, n as usize)) } };
        if typ == 1 || typ == 7 { arr = vista(if num < 5.0 { offset - 4.0 } else { voff }, num)?; }
        if typ == 2 {
            let o0 = if num < 5.0 { offset - 4.0 } else { voff };
            match gb(data, o0) { Some(c) if c < 128 => {
                // una cadena de miles de millones de letras: V8 se queda sin memoria o da RangeError; la app no la abre
                if num > TOPE_NUM { return Err(MAL); } let mut s = String::new(); let mut k = 0.0; while k < num - 1.0 { s.push(char::from(gb(data, o0 + k).unwrap_or(0))); k += 1.0; } arr = Val::Ascii(s); }
                _ => arr = vista(o0, num - 1.0)? }
        }
        if [3, 4, 5, 8, 9, 10, 11, 12].contains(&typ) && num > TOPE_NUM { return Err(MAL); }
        let mut v = Vec::new();
        let base = |lim: f64| if num < lim { offset - 4.0 } else { voff };
        match typ {
            3 => { let b = base(3.0); for j in 0..num as usize { v.push(bin.u16(data, b + 2.0 * j as f64)); } arr = Val::Num(v); }
            4 => { let b = base(2.0); for j in 0..num as usize { v.push(bin.u32(data, b + 4.0 * j as f64)); } arr = Val::Num(v); }
            5 => { for j in 0..num as usize { let p = voff + j as f64 * 8.0; v.push(bin.u32(data, p) / bin.u32(data, p + 4.0)); } arr = Val::Num(v); }
            8 => { let b = base(3.0); for j in 0..num as usize { v.push(bin.i16(data, b + 2.0 * j as f64)); } arr = Val::Num(v); }
            9 => { let b = base(2.0); for j in 0..num as usize { v.push(bin.i32(data, b + 4.0 * j as f64)); } arr = Val::Num(v); }
            10 => { for j in 0..num as usize { let p = voff + j as f64 * 8.0; v.push(bin.i32(data, p) / bin.i32(data, p + 4.0)); } arr = Val::Num(v); }
            11 => { for j in 0..num as usize { v.push(bin.f32(data, voff + j as f64 * 4.0)); } arr = Val::Num(v); }
            12 => { for j in 0..num as usize { v.push(bin.f64(data, voff + j as f64 * 8.0)); } arr = Val::Num(v); }
            _ => {}
        }
        ifd.t.insert(tag, arr.clone());
        let dslr = tag == 330 && matches!(ifd.t.get(&272), Some(Val::Ascii(s)) if s == "DSLR-A100");
        if !dslr && (tag == 330 || tag == 34665 || (tag == 50740 && bin.u16(data, bin.u32_arr(data, &arr)) < 300.0)) {
            let oarr: Vec<f64> = if tag == 50740 { vec![bin.u32_arr(data, &arr)] } else { (0..arr.len()).map(|k| arr.at(data, k).unwrap_or(f64::NAN)).collect() };
            let mut sub = Vec::new();
            // UTIF._readIFD(bin, data, oarr[j], ...): un desplazamiento NaN lee todo como undefined (0)
            for o in oarr { read_ifd(bin, data, if o.is_nan() { f64::NAN } else { o }, &mut sub, depth + 1, cuenta)?; }
        }
        if tag == 37500 {
            // bin.readASCII(mn, 0, 5): String.fromCharCode de cada elemento (ToUint16); una cadena entera da NaN → "\0"
            let s5: String = (0..5).map(|k| match (&arr, arr.at(data, k)) { (Val::Ascii(_), _) => '\0', (_, Some(x)) => char::from_u32((ti32(x) as u32) & 0xffff).unwrap_or('\u{FFFD}'), (_, None) => '\0' }).collect();
            if s5 == "Nikon" {
                // UTIF.decode(mn.slice(10).buffer): un arreglo normal no tiene .buffer → se decodifica un búfer vacío
                let sub: Vec<u8> = match &arr { Val::Bytes(o, n) => data[(o + 10).min(o + n)..o + n].to_vec(), _ => Vec::new() };
                decode(&sub, cuenta, depth + 1)?;
            } else if bin.u16(data, voff) < 300.0 {
                let mut sub = Vec::new(); read_ifd(bin, data, voff, &mut sub, depth + 1, cuenta)?;
            }
        }
        i += 1.0;
    }
    ifds.push(ifd);
    Ok(offset)
}

/// UTIF.decode: las páginas (IFD) del archivo.
fn decode(data: &[u8], cuenta: &mut usize, depth: usize) -> R<Vec<Ifd>> {
    let id: Vec<u8> = (0..2).map(|k| gb(data, k as f64).unwrap_or(0)).collect();
    let bin = Bin { le: id == b"II" };
    let mut offset = 2.0;
    let _num = bin.u16(data, offset); offset += 2.0;
    let mut ifdo = bin.u32(data, offset);
    let mut ifds = Vec::new();
    loop {
        let noff = read_ifd(&bin, data, ifdo, &mut ifds, depth, cuenta)?;
        ifdo = bin.u32(data, noff);
        if ifdo == 0.0 { break; }
    }
    Ok(ifds)
}

// ---------------------------------------------------------------- decompresores

/// La tabla del LZW es global en UTIF.js: sirve para todas las tiras de un archivo y también para los archivos que se
/// abran después en la misma página, así que un TIFF roto puede estropear la tabla para los siguientes. Aquí se empieza
/// limpia en cada archivo (como la app en una página recién abierta) y se comparte entre las tiras del archivo.
struct Lzw { tb: Vec<u32>, tn: Vec<u16>, chr: Vec<u8> }
thread_local! { static LZW: std::cell::RefCell<Option<Lzw>> = const { std::cell::RefCell::new(None) }; }

fn copy_data(s: &[u8], so: f64, t: &mut U8, to: f64, l: f64) {
    let mut i = 0.0;
    while i < l { for k in 0..4 { let k = k as f64; t.set(to + i + k, fnan(gb(s, so + i + k))); } i += 4.0; }
}
fn copy_chr(chr: &mut [u8], so: f64, to: f64, l: f64) {
    let mut i = 0.0;
    while i < l { for k in 0..4 { let k = k as f64; let v = fnan(gb(chr, so + i + k)); let mut t = U8 { d: chr }; t.set(to + i + k, v); } i += 4.0; }
}

fn lzw(data: &[u8], off: Option<f64>, tgt: &mut U8, toff: f64) -> R<()> {
    LZW.with(|c| lzw_en(&mut c.borrow_mut(), data, off, tgt, toff))
}
fn lzw_en(g: &mut Option<Lzw>, data: &[u8], off: Option<f64>, tgt: &mut U8, mut toff: f64) -> R<()> {
    if g.is_none() {
        let mut tb = vec![0u32; 0xffff]; let mut tn = vec![0u16; 0xffff]; let mut chr = vec![0u8; 2_000_000];
        for i in 0..256 { chr[i << 2] = i as u8; tb[i] = (i << 2) as u32; tn[i] = 1; }
        *g = Some(Lzw { tb, tn, chr });
    }
    let t = g.as_mut().unwrap();
    let (mut totl, mut chrl): (i64, f64) = (258, (258 << 2) as f64);
    let mut bits: i32 = 9;
    let mut boff: i32 = ti32(off.unwrap_or(f64::NAN)).wrapping_shl(3);
    let (clear, eoi) = (256i64, 257i64);
    let mut old: i64 = 0;
    let tope = (data.len() as i64) * 8 + 64;
    let rd = |boff: i32| -> i32 {
        let ix = |k: i32| (boff.wrapping_add(k) as u32 >> 3) as f64;
        (b0(gb(data, ix(0))) << 16) | (b0(gb(data, ix(8))) << 8) | b0(gb(data, ix(16)))
    };
    let code_de = |v: i32, boff: i32, bits: i32| -> i64 {
        let sh = (24 - (boff & 7) - bits) as u32 & 31;
        ((v >> sh) & (1i32.wrapping_shl(bits as u32 & 31).wrapping_sub(1))) as i64
    };
    let mut vueltas: i64 = 0;
    loop {
        vueltas += 1;
        // UTIF.js no tiene más salida que el código de fin: pasado el final de los datos se quedaría dando vueltas
        if (boff as u32 as i64) > tope || vueltas > tope + 1_000_000 { return Err(Error("lzw sin fin")); }
        let v = rd(boff); let mut code = code_de(v, boff, bits); boff = boff.wrapping_add(bits);
        if code == eoi { break; }
        if code == clear {
            bits = 9; totl = 258; chrl = (258 << 2) as f64;
            let v = rd(boff); code = code_de(v, boff, bits); boff = boff.wrapping_add(bits);
            if code == eoi { break; }
            tgt.set(toff, code as f64); toff += 1.0;
        } else if code < totl {
            let cd = t.tb.get(code as usize).map(|&x| x as f64).unwrap_or(f64::NAN);
            let cl = t.tn.get(code as usize).map(|&x| x as f64).unwrap_or(f64::NAN);
            copy_data(&t.chr, cd, tgt, toff, cl); toff += cl;
            if old >= totl {
                if (totl as usize) < t.tb.len() { t.tb[totl as usize] = tu32(chrl); }
                // chr[tab[totl]] = cd[0]: cd es un número, cd[0] es undefined → 0
                let ix = t.tb.get(totl as usize).map(|&x| x as f64).unwrap_or(f64::NAN);
                U8 { d: &mut t.chr }.set(ix, f64::NAN);
                if (totl as usize) < t.tn.len() { t.tn[totl as usize] = 1; }
                chrl = (ti32(chrl + 1.0 + 3.0) & !3) as f64; totl += 1;
            } else {
                if (totl as usize) < t.tb.len() { t.tb[totl as usize] = tu32(chrl); }
                let nit = t.tb.get(old as usize).map(|&x| x as f64).unwrap_or(f64::NAN);
                let mut nil = t.tn.get(old as usize).map(|&x| x as f64).unwrap_or(f64::NAN);
                copy_chr(&mut t.chr, nit, chrl, nil);
                let vv = fnan(gb(&t.chr, cd)); U8 { d: &mut t.chr }.set(chrl + nil, vv); nil += 1.0;
                if (totl as usize) < t.tn.len() { t.tn[totl as usize] = (ti32(nil) as u32 & 0xffff) as u16; } totl += 1;
                chrl = (ti32(chrl + nil + 3.0) & !3) as f64;
            }
            if totl + 1 == 1i32.wrapping_shl(bits as u32 & 31) as i64 { bits += 1; }
        } else {
            if old >= totl { if (totl as usize) < t.tb.len() { t.tb[totl as usize] = tu32(chrl); } if (totl as usize) < t.tn.len() { t.tn[totl as usize] = 0; } totl += 1; }
            else {
                if (totl as usize) < t.tb.len() { t.tb[totl as usize] = tu32(chrl); }
                let nit = t.tb.get(old as usize).map(|&x| x as f64).unwrap_or(f64::NAN);
                let mut nil = t.tn.get(old as usize).map(|&x| x as f64).unwrap_or(f64::NAN);
                copy_chr(&mut t.chr, nit, chrl, nil);
                let vv = fnan(gb(&t.chr, chrl)); U8 { d: &mut t.chr }.set(chrl + nil, vv); nil += 1.0;
                if (totl as usize) < t.tn.len() { t.tn[totl as usize] = (ti32(nil) as u32 & 0xffff) as u16; } totl += 1;
                copy_data(&t.chr, chrl, tgt, toff, nil); toff += nil;
                chrl = (ti32(chrl + nil + 3.0) & !3) as f64;
            }
            if totl + 1 == 1i32.wrapping_shl(bits as u32 & 31) as i64 { bits += 1; }
        }
        old = code;
    }
    Ok(())
}

fn packbits(data: &[u8], off: Option<f64>, len: Option<f64>, tgt: &mut U8, mut toff: f64) {
    let (Some(mut off), Some(len)) = (off, len) else { return };
    let lim = off + len;
    let sa = |i: f64| gb(data, i).map(|x| x as i8 as f64);
    while off < lim {
        let n = sa(off); off += 1.0;
        let Some(n) = n else { continue };
        if n >= 0.0 && n < 128.0 { let mut i = 0.0; while i < n + 1.0 { tgt.set(toff, sa(off).map(|x| tu8(x) as f64).unwrap_or(f64::NAN)); toff += 1.0; off += 1.0; i += 1.0; } }
        if n >= -127.0 && n < 0.0 { let v = sa(off).map(|x| tu8(x) as f64).unwrap_or(f64::NAN); let mut i = 0.0; while i < -n + 1.0 { tgt.set(toff, v); toff += 1.0; i += 1.0; } off += 1.0; }
    }
}

fn thunder(data: &[u8], off: Option<f64>, len: Option<f64>, tgt: &mut U8, toff: f64) {
    let (Some(mut off), Some(len)) = (off, len) else { return };
    let d2 = [0i32, 1, 0, -1]; let d3 = [0i32, 1, 2, 3, 0, -3, -2, -1];
    let lim = off + len; let mut qoff: i64 = (toff * 2.0) as i64; let mut px: i32 = 0;
    let mut pon = |tgt: &mut U8, qoff: i64, px: i32| { let ix = ((qoff as u64 as u32) >> 1) as f64; if let Some(o) = tgt.get(ix) { let sh = (4 * (1 - (qoff as i32 & 1))) as u32 & 31; tgt.set(ix, (o as i32 | px.wrapping_shl(sh)) as f64); } };
    while off < lim {
        let b = b0(gb(data, off)); let msk = (b as u32) >> 6; let n = b & 63; off += 1.0;
        if msk == 3 { px = n & 15; pon(tgt, qoff, px); qoff += 1; }
        if msk == 0 { for _ in 0..n { pon(tgt, qoff, px); qoff += 1; } }
        if msk == 2 { for i in 0..2 { let d = (n as u32 >> (3 * (1 - i))) & 7; if d != 4 { px += d3[d as usize]; pon(tgt, qoff, px); qoff += 1; } } }
        if msk == 1 { for i in 0..3 { let d = (n as u32 >> (2 * (2 - i))) & 3; if d != 2 { px += d2[d as usize]; pon(tgt, qoff, px); qoff += 1; } } }
    }
}

/// pako.inflate (1.x): zlib o gzip detectado por la cabecera; un flujo cortado devuelve lo que salga; una suma de
/// comprobación mal escrita es un error; lo que haya después del final no importa.
fn pako_inflate(src: &[u8]) -> R<Vec<u8>> {
    if src.is_empty() { return Err(Error("buffer error")); }
    if src.len() >= 2 && src[0] == 0x1f && src[1] == 0x8b {
        use std::io::Read;
        let mut d = flate2::bufread::GzDecoder::new(src); let mut out = Vec::new();
        return match d.read_to_end(&mut out) { Ok(_) => Ok(out), Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => Ok(out), Err(_) => Err(Error("gzip")) };
    }
    let mut d = flate2::Decompress::new(true);
    let mut out: Vec<u8> = Vec::with_capacity(src.len() * 4 + 1024);
    loop {
        if out.capacity() - out.len() < 1 << 16 { out.reserve(1 << 20); }
        let (i0, o0) = (d.total_in(), d.total_out());
        match d.decompress_vec(&src[d.total_in() as usize..], &mut out, flate2::FlushDecompress::None) {
            Ok(flate2::Status::StreamEnd) => return Ok(out),
            // sin avance: el flujo se acabó a medias (o falta la suma de comprobación): pako devuelve lo que salió
            Ok(_) => if d.total_in() == i0 && d.total_out() == o0 { return Ok(out); },
            Err(_) => return Err(Error("incorrect")),
        }
    }
}

thread_local! { static ALLOW2D: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) }; }

fn ccitt_tablas() -> &'static (HashMap<String, i64>, HashMap<String, i64>, HashMap<&'static str, i64>) {
    static T: std::sync::OnceLock<(HashMap<String, i64>, HashMap<String, i64>, HashMap<&'static str, i64>)> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let term_w = "00110101,000111,0111,1000,1011,1100,1110,1111,10011,10100,00111,01000,001000,000011,110100,110101,101010,101011,0100111,0001100,0001000,0010111,0000011,0000100,0101000,0101011,0010011,0100100,0011000,00000010,00000011,00011010,00011011,00010010,00010011,00010100,00010101,00010110,00010111,00101000,00101001,00101010,00101011,00101100,00101101,00000100,00000101,00001010,00001011,01010010,01010011,01010100,01010101,00100100,00100101,01011000,01011001,01011010,01011011,01001010,01001011,00110010,00110011,00110100";
        let term_b = "0000110111,010,11,10,011,0011,0010,00011,000101,000100,0000100,0000101,0000111,00000100,00000111,000011000,0000010111,0000011000,0000001000,00001100111,00001101000,00001101100,00000110111,00000101000,00000010111,00000011000,000011001010,000011001011,000011001100,000011001101,000001101000,000001101001,000001101010,000001101011,000011010010,000011010011,000011010100,000011010101,000011010110,000011010111,000001101100,000001101101,000011011010,000011011011,000001010100,000001010101,000001010110,000001010111,000001100100,000001100101,000001010010,000001010011,000000100100,000000110111,000000111000,000000100111,000000101000,000001011000,000001011001,000000101011,000000101100,000001011010,000001100110,000001100111";
        let make_w = "11011,10010,010111,0110111,00110110,00110111,01100100,01100101,01101000,01100111,011001100,011001101,011010010,011010011,011010100,011010101,011010110,011010111,011011000,011011001,011011010,011011011,010011000,010011001,010011010,011000,010011011";
        let make_b = "0000001111,000011001000,000011001001,000001011011,000000110011,000000110100,000000110101,0000001101100,0000001101101,0000001001010,0000001001011,0000001001100,0000001001101,0000001110010,0000001110011,0000001110100,0000001110101,0000001110110,0000001110111,0000001010010,0000001010011,0000001010100,0000001010101,0000001011010,0000001011011,0000001100100,0000001100101";
        let make_a = "00000001000,00000001100,00000001101,000000010010,000000010011,000000010100,000000010101,000000010110,000000010111,000000011100,000000011101,000000011110,000000011111";
        let add = |m: &mut HashMap<String, i64>, s: &str, i0: i64, inc: i64| { for (i, k) in s.split(',').enumerate() { m.insert(k.to_string(), i0 + i as i64 * inc); } };
        let (mut w, mut b) = (HashMap::new(), HashMap::new());
        add(&mut w, term_w, 0, 1); add(&mut w, make_w, 64, 64); add(&mut w, make_a, 1792, 64);
        add(&mut b, term_b, 0, 1); add(&mut b, make_b, 64, 64); add(&mut b, make_a, 1792, 64);
        let d: HashMap<&'static str, i64> = [("1", 0), ("011", 1), ("000011", 2), ("0000011", 3), ("010", -1), ("000010", -2), ("0000010", -3)].into_iter().collect();
        (w, b, d)
    })
}

/// Un número de JavaScript que puede ser undefined (None) o NaN.
type Jn = Option<f64>;
fn jn(v: Jn) -> f64 { v.unwrap_or(f64::NAN) }

fn find_diff(line: &[i64], x: Jn, clr: i64) -> Jn {
    // line[i] >= x: con x undefined o NaN, siempre falso
    let Some(x) = x else { return None }; if x.is_nan() { return None; }
    let mut i = 0;
    while i < line.len() { if line[i] as f64 >= x && line.get(i + 1).copied() == Some(clr) { return Some(line[i] as f64); } i += 2; }
    None
}
fn make_diff(line: &[i64]) -> Vec<i64> {
    let mut out = Vec::new(); if line.first() == Some(&1) { out.extend([0, 1]); }
    for i in 1..line.len() { if line[i - 1] != line[i] { out.extend([i as i64, line[i]]); } }
    let n = line.len() as i64; out.extend([n, 0, n, 1]); out
}
fn add_n(arr: &mut Vec<i64>, n: f64, val: i64) -> R<()> { if n > 1e8 { return Err(MAL); } let mut i = 0.0; while i < n { arr.push(val); i += 1.0; } Ok(()) }
fn write_bits(bits: &[i64], tgt: &mut U8, boff: f64) {
    for (i, &b) in bits.iter().enumerate() {
        let p = boff + i as f64; let ix = ((p as i64 as u64 as u32) >> 3) as f64;
        if let Some(o) = tgt.get(ix) { let sh = (7 - (ti32(p) & 7)) as u32 & 31; tgt.set(ix, (o as i32 | (b as i32).wrapping_shl(sh)) as f64); }
    }
}
fn bit_en(data: &[u8], boff: i64, fo: f64) -> Option<i64> {
    let byte = b0(gb(data, ((boff as u64 as u32) >> 3) as f64)) as u32;
    if fo == 1.0 { Some(((byte >> (7 - (boff & 7)) as u32) & 1) as i64) } else if fo == 2.0 { Some(((byte >> (boff & 7) as u32) & 1) as i64) } else { None }
}

fn g3(data: &[u8], off: Jn, slen: Jn, tgt: &mut U8, toff: f64, w: f64, fo: f64) -> R<()> {
    let (lw, lb, dm) = ccitt_tablas();
    let lens = |clr: i64, wrd: &str| -> Option<i64> { if clr == 0 { lw.get(wrd).copied() } else { lb.get(wrd).copied() } };
    let mut boff: i64 = ti32(jn(off)).wrapping_shl(3) as i64;
    let mut len: i64 = 0; let mut wrd = String::new();
    let mut line: Vec<i64> = Vec::new(); let mut pline: Vec<i64> = Vec::new();
    { let mut i = 0.0; while i < w { line.push(0); i += 1.0; if line.len() > 100_000_000 { return Err(MAL); } } }
    let (mut a0, mut b1, mut b2): (Jn, Jn, Jn) = (Some(0.0), Some(0.0), Some(0.0)); let mut clr: i64 = 0;
    let mut y: f64 = -1.0; let mut mode_h = false; let mut to_read = 0; let mut is1d = false;
    let bipl = (w / 8.0).ceil() * 8.0;
    let fin = jn(off) + jn(slen);
    while (((boff as u64 as u32) >> 3) as f64) < fin {
        let a0n = jn(a0);
        b1 = find_diff(&pline, Some(a0n + if a0n == 0.0 { 0.0 } else { 1.0 }), 1 - clr); b2 = find_diff(&pline, b1, clr);
        let bit = bit_en(data, boff, fo).unwrap_or(0);
        boff += 1; wrd.push(if bit == 1 { '1' } else { '0' });
        if wrd.len() > 10_000_000 { return Err(MAL); }
        if is1d {
            if let Some(dl) = lens(clr, &wrd) { wrd.clear(); len += dl; if dl < 64 { add_n(&mut line, len as f64, clr)?; clr = 1 - clr; len = 0; } }
        } else if mode_h {
            if let Some(dl) = lens(clr, &wrd) { wrd.clear(); len += dl; if dl < 64 { add_n(&mut line, len as f64, clr)?; a0 = Some(jn(a0) + len as f64); clr = 1 - clr; len = 0; to_read -= 1; if to_read == 0 { mode_h = false; } } }
        } else {
            if wrd == "0001" { wrd.clear(); add_n(&mut line, jn(b2) - jn(a0), clr)?; a0 = b2; }
            if wrd == "001" { wrd.clear(); mode_h = true; to_read = 2; }
            if let Some(&d) = dm.get(wrd.as_str()) { let a1 = jn(b1) + d as f64; add_n(&mut line, a1 - jn(a0), clr)?; a0 = Some(a1); wrd.clear(); clr = 1 - clr; }
        }
        if wrd.ends_with("000000000001") {
            if y >= 0.0 { write_bits(&line, tgt, toff * 8.0 + y * bipl); }
            if fo == 1.0 || fo == 2.0 { is1d = bit_en(data, boff, fo).unwrap() == 1; }
            boff += 1;
            let allow = ALLOW2D.with(|a| { if a.get().is_none() { a.set(Some(is1d)); } a.get().unwrap() });
            if !allow { is1d = true; boff -= 1; }
            wrd.clear(); clr = 0; y += 1.0; a0 = Some(0.0);
            pline = make_diff(&line); line = Vec::new();
        }
    }
    if line.len() as f64 == w { write_bits(&line, tgt, toff * 8.0 + y * bipl); }
    Ok(())
}

fn g4(data: &[u8], off: Jn, slen: Jn, tgt: &mut U8, toff: f64, w: f64, fo: f64) -> R<()> {
    let (lw, lb, dm) = ccitt_tablas();
    let lens = |clr: i64, wrd: &str| -> Option<i64> { if clr == 0 { lw.get(wrd).copied() } else { lb.get(wrd).copied() } };
    let mut boff: i64 = ti32(jn(off)).wrapping_shl(3) as i64;
    let mut len: i64 = 0; let mut wrd = String::new();
    let mut line: Vec<i64> = Vec::new();
    let mut pline: Vec<i64> = Vec::new(); { let mut i = 0.0; while i < w { pline.push(0); i += 1.0; if pline.len() > 100_000_000 { return Err(MAL); } } }
    pline = make_diff(&pline);
    let (mut a0, mut b1, mut b2): (Jn, Jn, Jn) = (Some(0.0), Some(0.0), Some(0.0)); let mut clr: i64 = 0;
    let mut y: f64 = 0.0; let mut mode_h = false; let mut to_read = 0;
    let bipl = (w / 8.0).ceil() * 8.0;
    let fin = jn(off) + jn(slen);
    while (((boff as u64 as u32) >> 3) as f64) < fin {
        let a0n = jn(a0);
        b1 = find_diff(&pline, Some(a0n + if a0n == 0.0 { 0.0 } else { 1.0 }), 1 - clr); b2 = find_diff(&pline, b1, clr);
        let bit = bit_en(data, boff, fo).unwrap_or(0);
        boff += 1; wrd.push(if bit == 1 { '1' } else { '0' });
        if wrd.len() > 10_000_000 { return Err(MAL); }
        if mode_h {
            if let Some(dl) = lens(clr, &wrd) { wrd.clear(); len += dl; if dl < 64 { add_n(&mut line, len as f64, clr)?; a0 = Some(jn(a0) + len as f64); clr = 1 - clr; len = 0; to_read -= 1; if to_read == 0 { mode_h = false; } } }
        } else {
            if wrd == "0001" { wrd.clear(); add_n(&mut line, jn(b2) - jn(a0), clr)?; a0 = b2; }
            if wrd == "001" { wrd.clear(); mode_h = true; to_read = 2; }
            if let Some(&d) = dm.get(wrd.as_str()) { let a1 = jn(b1) + d as f64; add_n(&mut line, a1 - jn(a0), clr)?; a0 = Some(a1); wrd.clear(); clr = 1 - clr; }
        }
        if line.len() as f64 == w && !mode_h {
            write_bits(&line, tgt, toff * 8.0 + y * bipl);
            clr = 0; y += 1.0; a0 = Some(0.0);
            pline = make_diff(&line); line = Vec::new();
        }
    }
    Ok(())
}

/// UTIF.decode._decompress
fn decompress(img: &Ifd, data: &[u8], off: Jn, len: Jn, cmpr: f64, tgt: &mut U8, toff: f64, fo: f64, w: f64, is_le: bool) -> R<bool> {
    let tlen = tgt.d.len() as f64;
    let mut a_rgb = false;
    if cmpr == 1.0 || (len == Some(tlen) && cmpr != 32767.0) {
        if let (Some(off), Some(len)) = (off, len) { let mut j = 0.0; while j < len { tgt.set(toff + j, fnan(gb(data, off + j))); j += 1.0; } }
    }
    else if cmpr == 3.0 { g3(data, off, len, tgt, toff, w, fo)?; }
    else if cmpr == 4.0 { g4(data, off, len, tgt, toff, w, fo)?; }
    else if cmpr == 5.0 { lzw(data, off, tgt, toff)?; }
    else if cmpr == 6.0 { a_rgb = jpeg_viejo(img, data, off, len, tgt, toff)?; }
    else if cmpr == 7.0 { a_rgb = jpeg_nuevo(img, data, off, len, tgt, toff)?; }
    else if cmpr == 8.0 {
        // new Uint8Array(data.buffer, off, len): sin off desde 0, sin len hasta el final; RangeError si no cabe
        let o = off.unwrap_or(0.0); let l = len.unwrap_or(data.len() as f64 - o);
        if !(o >= 0.0 && l >= 0.0 && o + l <= data.len() as f64 && o.fract() == 0.0) { return Err(MAL); }
        let bin = pako_inflate(&data[o as usize..(o + l) as usize])?;
        for (i, &b) in bin.iter().enumerate() { tgt.set(toff + i as f64, b as f64); }
    }
    else if cmpr == 32767.0 || cmpr == 34713.0 { return Err(Error("raw")); }
    else if cmpr == 32773.0 { packbits(data, off, len, tgt, toff); }
    else if cmpr == 32809.0 { thunder(data, off, len, tgt, toff); }
    // otra compresión: UTIF lo anota y sigue (el trozo queda como estaba)

    let bps = if img.has(258) { jmin(32.0, img.o(data, 258, 1.0)) } else { 1.0 };
    let noc = img.o(data, 277, 1.0);
    let bpp = ((ti32(bps * noc) as u32) >> 3) as f64;
    let h = if img.has(278) { jn(img.n(data, 278, 0)) } else { jn(img.n(data, 257, 0)) };
    let bpl = (bps * noc * w / 8.0).ceil();
    if bps == 16.0 && !is_le && !img.has(33422) {
        let mut y = 0.0;
        while y < h { let roff = toff + y * bpl; let mut x = 1.0; while x < bpl { let t = fnan(tgt.get(roff + x)); let v = fnan(tgt.get(roff + x - 1.0)); tgt.set(roff + x, v); tgt.set(roff + x - 1.0, t); x += 2.0; } y += 1.0; if y > 1e8 { break; } }
    }
    if img.has(317) && img.n(data, 317, 0) == Some(2.0) {
        let mut y = 0.0;
        while y < h {
            let nt = toff + y * bpl;
            let g = |tgt: &U8, i: f64| fnan(tgt.get(i));
            if bps == 16.0 { let mut j = bpp; while j < bpl {
                let a = (ti32(g(tgt, nt + j + 1.0)) << 8) | ti32(g(tgt, nt + j)); let b = (ti32(g(tgt, nt + j - bpp + 1.0)) << 8) | ti32(g(tgt, nt + j - bpp));
                let nv = a as f64 + b as f64; tgt.set(nt + j, (ti32(nv) & 255) as f64); tgt.set(nt + j + 1.0, ((tu32(nv) >> 8) & 255) as f64); j += 2.0; } }
            else if noc == 3.0 { let mut j = 3.0; while j < bpl { for k in 0..3 { let k = k as f64; let v = g(tgt, nt + j + k) + g(tgt, nt + j + k - 3.0); tgt.set(nt + j + k, (ti32(v) & 255) as f64); } j += 3.0; } }
            else { let mut j = bpp; while j < bpl { let v = g(tgt, nt + j) + g(tgt, nt + j - bpp); tgt.set(nt + j, (ti32(v) & 255) as f64); j += 1.0; } }
            y += 1.0; if y > 1e8 { break; }
        }
    }
    Ok(a_rgb)
}

/// Copia `data[o .. o + n]` a `buff` desde `b`; lo que cae fuera del archivo es undefined (0 en un Uint8Array).
fn copia_trozo(buff: &mut [u8], mut b: usize, data: &[u8], o: f64, n: f64) {
    let mut i = 0.0;
    while i < n && b < buff.len() { buff[b] = gb(data, o + i).unwrap_or(0); b += 1; i += 1.0; }
}

/// Decodifica con el JPEG de UTIF.js y copia el resultado a `tgt` desde `toff`.
fn jpeg_a(buff: &[u8], tgt: &mut U8, toff: f64) -> R<()> {
    let j = crate::jpeg_utif::decodificar(buff).map_err(|_| MAL)?;
    for (i, &v) in j.datos.iter().enumerate() { tgt.set(toff + i as f64, v as f64); }
    Ok(())
}

/// UTIF.decode._decodeNewJPEG (compresión 7). Devuelve si t262 pasa de 6 a 2.
fn jpeg_nuevo(img: &Ifd, data: &[u8], off: Jn, len: Jn, tgt: &mut U8, toff: f64) -> R<bool> {
    let tablas = img.t.get(&347);
    let tlen = tablas.map(|t| t.len() as f64).unwrap_or(0.0);
    let (o, l) = (jn(off), jn(len));
    let mut buff = nuevo_u8(tlen + l)?;
    if let Some(t) = tablas {
        let mut boff = 0usize;
        let mut i = 0usize;
        while (i as f64) < tlen - 1.0 {
            let v = t.at(data, i);
            if v == Some(255.0) && t.at(data, i + 1) == Some(217.0) { break; }
            if boff < buff.len() { buff[boff] = tu8(v.unwrap_or(f64::NAN)); }
            boff += 1; i += 1;
        }
        let (b1, b2) = (gb(data, o), gb(data, o + 1.0));
        if b1 != Some(255) || b2 != Some(216) {
            if boff < buff.len() { buff[boff] = b1.unwrap_or(0); } boff += 1;
            if boff < buff.len() { buff[boff] = b2.unwrap_or(0); } boff += 1;
        }
        copia_trozo(&mut buff, boff, data, o + 2.0, l - 2.0);
    } else {
        copia_trozo(&mut buff, 0, data, o, l);
    }
    // img["t262"][0]: sin t262, TypeError
    let t262 = img.t.get(&262).ok_or(MAL)?.at(data, 0);
    if t262 == Some(32803.0) || t262 == Some(34892.0) { return Err(Error("raw")); }
    jpeg_a(&buff, tgt, toff)?;
    Ok(t262 == Some(6.0))
}

/// UTIF.decode._decodeOldJPEGInit: solo importa dónde empieza el JPEG y si lanza al preparar unas tablas
/// que después no se usan (el JPEG siempre se lee desde `jpegOffset`).
fn jpeg_viejo_ini(img: &Ifd, data: &[u8], off: f64) -> R<f64> {
    let jif = img.t.get(&513); let jifoff = if jif.is_some() { img.o(data, 513, 0.0) } else { 0.0 };
    let jifl = img.t.get(&514); let jiflen = if jifl.is_some() { img.o(data, 514, 0.0) } else { 0.0 };
    let stag = img.t.get(&324).or_else(|| img.t.get(&273)).or(jif);
    let spp = img.o(data, 277, 1.0);
    let (mut soff, mut tiled) = (0.0, false);
    if let Some(st) = stag { soff = jn(st.at(data, 0)); tiled = st.len() > 1; }
    if !tiled {
        if gb(data, off) == Some(255) && gb(data, off + 1.0) == Some(216) { return Ok(off); }
        if jif.is_some() {
            let mut joff = 0.0;
            if gb(data, off + jifoff) == Some(255) && gb(data, off + jifoff + 1.0) == Some(216) { joff = off + jifoff; }
            return Ok(joff);
        }
    }
    let mut tablas: Option<Vec<u8>> = None;
    if jif.is_some() && jifl.is_some() && jiflen >= 2.0 && jifoff + jiflen <= soff {
        let n = if gb(data, off + jifoff + jiflen - 2.0) == Some(255) && gb(data, off + jifoff + jiflen - 1.0) == Some(216) { jiflen - 2.0 } else { jiflen };
        let mut t = nuevo_u8(n)?;
        let tl = t.len(); copia_trozo(&mut t, 0, data, off + jifoff, tl as f64);
        tablas = Some(t);
    }
    match tablas {
        None => {
            // las tablas se arman con t519, t520 y t521; sin alguna, lanza (siempre llevan SOF0)
            if !img.has(519) || !img.has(520) || !img.has(521) { return Err(MAL); }
        }
        Some(t) => {
            let hay_sof = t.windows(2).any(|w| w[0] == 255 && w[1] == 192);
            if !hay_sof {
                let n = nuevo_u8(t.len() as f64 + 10.0 + 3.0 * spp)?;
                if t.len() > n.len() { return Err(MAL); } // tmptab.set(tables): RangeError
            }
        }
    }
    if !(gb(data, soff) == Some(255) && gb(data, soff + 1.0) == Some(218)) { nuevo_u8(2.0 + 6.0 + 2.0 * spp)?; }
    Ok(off)
}

/// UTIF.decode._decodeOldJPEG (compresión 6). Devuelve si t262 pasa de 6 a 2.
fn jpeg_viejo(img: &Ifd, data: &[u8], off: Jn, len: Jn, tgt: &mut U8, toff: f64) -> R<bool> {
    let o = jn(off);
    let jo = jpeg_viejo_ini(img, data, o)?;
    let dlen = o + jn(len) - jo;
    let mut buff = nuevo_u8(dlen)?;
    let n = buff.len() as f64; copia_trozo(&mut buff, 0, data, jo, n);
    jpeg_a(&buff, tgt, toff)?;
    Ok(img.t.get(&262).map(|t| t.at(data, 0) == Some(6.0)).unwrap_or(false))
}

/// img["t262"][0] = 2. Si la etiqueta es un Uint8Array sobre el archivo, se escribe en el propio archivo.
fn t262_a_rgb(datos: &mut Cow<[u8]>, img: &mut Ifd) {
    match img.t.get_mut(&262) {
        Some(Val::Num(v)) => { if !v.is_empty() { v[0] = 2.0; } }
        Some(Val::Bytes(o, n)) => { if *n > 0 { let o = *o; datos.to_mut()[o] = 2; } }
        Some(Val::Ascii(_)) => { img.t.insert(262, Val::Num(vec![2.0])); }
        None => {}
    }
}

/// new Uint8Array(n): ToIndex (negativo o enorme: RangeError). Más de 2 GB se trata como sin memoria.
fn nuevo_u8(n: f64) -> R<Vec<u8>> { let n = if n.is_nan() { 0.0 } else { n.trunc() }; if n < 0.0 || n > 2e9 { return Err(MAL); } Ok(vec![0u8; n as usize]) }

/// UTIF.decodeImage: los bytes sin comprimir de la página (img.data) y su ancho y alto.
fn decode_image(datos: &mut Cow<[u8]>, img: &mut Ifd) -> R<(f64, f64, Vec<u8>)> {
    let data: &[u8] = &datos.clone();
    let is_le = data.len() >= 2 && &data[..2] == b"II";
    let w = jn(img.n(data, 256, 0)); let h = jn(img.n(data, 257, 0));
    let cmpr = img.o(data, 259, 1.0);
    let fo = img.o(data, 266, 1.0);
    let mut bipp = if let Some(v) = img.t.get(&258) { jmin(32.0, jn(v.at(data, 0))) * v.len() as f64 } else { img.o(data, 277, 1.0) };
    // img["t262"][0] lanza si no hay t262 (solo se mira con compresión 1, t279 y t278)
    if cmpr == 1.0 && img.has(279) && img.has(278) {
        let t262 = img.t.get(&262).ok_or(MAL)?;
        if t262.at(data, 0) == Some(32803.0) { bipp = (jn(img.n(data, 279, 0)) * 8.0 / (w * jn(img.n(data, 278, 0)))).round_ties_js(); }
    }
    let bipl = (w * bipp / 8.0).ceil() * 8.0;
    let soff = img.t.get(&273).or_else(|| img.t.get(&324)).ok_or(MAL)?.clone();
    let mut bcnt: Option<Val> = img.t.get(&279).cloned();
    let bytes_len = h * ((tu32(bipl) >> 3) as f64);
    if cmpr == 1.0 && soff.len() == 1 { bcnt = Some(Val::Num(vec![bytes_len])); }
    if bcnt.is_none() { bcnt = img.t.get(&325).cloned(); }
    let mut bytes = nuevo_u8(bytes_len)?;
    let bilen: f64;
    if img.has(322) {
        let bc = bcnt.ok_or(MAL)?;
        let tw = jn(img.n(data, 322, 0)); let th = jn(img.t.get(&323).ok_or(MAL)?.at(data, 0));
        let tx = ((w + tw - 1.0) / tw).floor(); let ty = ((h + th - 1.0) / th).floor();
        let tlen = ti32((tw * th * bipp / 8.0).ceil()) as f64;
        let mut tbuff = nuevo_u8(tlen)?;
        if tx * ty > 50_000_000.0 { return Err(MAL); }
        let mut y = 0.0;
        while y < ty {
            let mut x = 0.0;
            while x < tx {
                let i = (y * tx + x) as usize;
                tbuff.iter_mut().for_each(|b| *b = 0);
                let rgb = { let d: &[u8] = datos; decompress(img, d, soff.at(d, i), bc.at(d, i), cmpr, &mut U8 { d: &mut tbuff }, 0.0, fo, w, is_le)? };
                if rgb { t262_a_rgb(datos, img); }
                if cmpr == 6.0 { bytes = tbuff.clone(); }
                else { copy_tile(&tbuff, ti32((tw * bipp / 8.0).ceil()) as f64, th, &mut bytes, ti32((w * bipp / 8.0).ceil()) as f64, h, ti32((x * tw * bipp / 8.0).ceil()) as f64, y * th); }
                x += 1.0;
            }
            y += 1.0;
        }
        bilen = bytes.len() as f64 * 8.0;
    } else {
        let bc = bcnt.ok_or(MAL)?;
        let rps = jmin(if img.has(278) { jn(img.n(data, 278, 0)) } else { h }, h);
        let mut bl: f64 = 0.0;
        for i in 0..soff.len() {
            let rgb = { let d: &[u8] = datos; decompress(img, d, soff.at(d, i), bc.at(d, i), cmpr, &mut U8 { d: &mut bytes }, ti32((bl / 8.0).ceil()) as f64, fo, w, is_le)? };
            if rgb { t262_a_rgb(datos, img); }
            bl += bipl * rps;
        }
        bilen = jmin(bl, bytes.len() as f64 * 8.0);
    }
    let n = ti32((bilen / 8.0).ceil());
    // new Uint8Array(bytes.buffer, 0, n): RangeError si n < 0 o no cabe
    if n < 0 || n as usize > bytes.len() { return Err(MAL); }
    bytes.truncate(n as usize);
    Ok((w, h, bytes))
}

trait RedondeoJs { fn round_ties_js(self) -> f64; }
impl RedondeoJs for f64 { fn round_ties_js(self) -> f64 { let f = self.floor(); if self - f >= 0.5 { f + 1.0 } else { f } } } // Math.round

fn copy_tile(tb: &[u8], tw: f64, th: f64, b: &mut [u8], w: f64, h: f64, xoff: f64, yoff: f64) {
    let xlim = jmin(tw, w - xoff); let ylim = jmin(th, h - yoff);
    let mut bb = U8 { d: b };
    let mut y = 0.0;
    while y < ylim { let tof = (yoff + y) * w + xoff; let sof = y * tw; let mut x = 0.0; while x < xlim { bb.set(tof + x, fnan(gb(tb, sof + x))); x += 1.0; } y += 1.0; }
}

/// UTIF.toRGBA8
fn to_rgba8(data_f: &[u8], img: &Ifd, w: f64, h: f64, dat: &[u8]) -> R<Vec<u8>> {
    let area = w * h; let qarea = area * 4.0;
    let mut out = nuevo_u8(area * 4.0)?;
    let mut o = U8 { d: &mut out };
    let d = |i: f64| gb(dat, i);
    let intp = img.o(data_f, 262, 2.0);
    let bps = if img.has(258) { jmin(32.0, img.o(data_f, 258, 1.0)) } else { 1.0 };
    let (wi, hi) = (w, h);
    if intp == 0.0 || intp == 1.0 {
        let bpl = (bps * w / 8.0).ceil();
        let mut y = 0.0;
        while y < hi {
            let off = y * bpl; let io = y * wi; let mut i = 0.0;
            let pon = |o: &mut U8, qi: f64, v: f64| { o.set(qi, v); o.set(qi + 1.0, v); o.set(qi + 2.0, v); o.set(qi + 3.0, 255.0); };
            let qi_de = |i: f64| (ti32(io + i).wrapping_shl(2)) as f64;
            if intp == 0.0 {
                if bps == 1.0 { while i < wi { let px = (b0(d(off + ((ti32(i) >> 3) as f64))) >> (7 - (ti32(i) & 7))) & 1; pon(&mut o, qi_de(i), ((1 - px) * 255) as f64); i += 1.0; } }
                if bps == 4.0 { i = 0.0; while i < wi { let px = (b0(d(off + ((ti32(i) >> 1) as f64))) >> ((4 - 4 * (ti32(i) & 1)) as u32 & 31)) & 15; pon(&mut o, qi_de(i), ((15 - px) * 17) as f64); i += 1.0; } }
                if bps == 8.0 { i = 0.0; while i < wi { pon(&mut o, qi_de(i), 255.0 - fnan(d(off + i))); i += 1.0; } }
            } else {
                if bps == 1.0 { while i < wi { let px = (b0(d(off + ((ti32(i) >> 3) as f64))) >> (7 - (ti32(i) & 7))) & 1; pon(&mut o, qi_de(i), (px * 255) as f64); i += 1.0; } }
                if bps == 2.0 { i = 0.0; while i < wi { let px = (b0(d(off + ((ti32(i) >> 2) as f64))) >> ((6 - 2 * (ti32(i) & 3)) as u32 & 31)) & 3; pon(&mut o, qi_de(i), (px * 85) as f64); i += 1.0; } }
                if bps == 8.0 { i = 0.0; while i < wi { pon(&mut o, qi_de(i), fnan(d(off + i))); i += 1.0; } }
                if bps == 16.0 { i = 0.0; while i < wi { let px = fnan(d(off + (2.0 * i + 1.0))); pon(&mut o, qi_de(i), jmin(255.0, px)); i += 1.0; } }
            }
            y += 1.0;
        }
    } else if intp == 2.0 {
        let smpls = img.t.get(&258).map(|v| v.len() as f64).unwrap_or(3.0);
        if bps == 8.0 {
            if smpls == 4.0 { let mut i = 0.0; while i < qarea { o.set(i, fnan(d(i))); i += 1.0; } }
            if smpls == 3.0 { let mut i = 0.0; while i < area { let qi = (ti32(i).wrapping_shl(2)) as f64; let ti = i * 3.0; o.set(qi, fnan(d(ti))); o.set(qi + 1.0, fnan(d(ti + 1.0))); o.set(qi + 2.0, fnan(d(ti + 2.0))); o.set(qi + 3.0, 255.0); i += 1.0; } }
        } else {
            if smpls == 4.0 { let mut i = 0.0; while i < area { let qi = (ti32(i).wrapping_shl(2)) as f64; let ti = i * 8.0 + 1.0; o.set(qi, fnan(d(ti))); o.set(qi + 1.0, fnan(d(ti + 2.0))); o.set(qi + 2.0, fnan(d(ti + 4.0))); o.set(qi + 3.0, fnan(d(ti + 6.0))); i += 1.0; } }
            if smpls == 3.0 { let mut i = 0.0; while i < area { let qi = (ti32(i).wrapping_shl(2)) as f64; let ti = i * 6.0 + 1.0; o.set(qi, fnan(d(ti))); o.set(qi + 1.0, fnan(d(ti + 2.0))); o.set(qi + 2.0, fnan(d(ti + 4.0))); o.set(qi + 3.0, 255.0); i += 1.0; } }
        }
    } else if intp == 3.0 {
        // var map = out["t320"]: sin mapa, map[mi] lanza TypeError
        let map = img.t.get(&320).ok_or(MAL)?;
        let mut i = 0.0;
        while i < area {
            let qi = (ti32(i).wrapping_shl(2)) as f64; let mi = d(i);
            let m = |k: f64| -> f64 { match mi { None => f64::NAN, Some(mi) => map.at(data_f, (k + mi as f64) as usize).map(|v| (ti32(v) >> 8) as f64).unwrap_or(0.0) } };
            // (map[x] >> 8): undefined >> 8 = 0; con mi undefined, el índice es NaN → undefined → 0
            let (r, g, b) = match mi { None => (0.0, 0.0, 0.0), Some(_) => (m(0.0), m(256.0), m(512.0)) };
            o.set(qi, r); o.set(qi + 1.0, g); o.set(qi + 2.0, b); o.set(qi + 3.0, 255.0); i += 1.0;
        }
    } else if intp == 5.0 {
        let smpls = img.t.get(&258).map(|v| v.len() as f64).unwrap_or(4.0);
        let got = if smpls > 4.0 { 1.0 } else { 0.0 };
        let mut i = 0.0;
        while i < area {
            let qi = (ti32(i).wrapping_shl(2)) as f64; let si = i * smpls;
            let c = 255.0 - fnan(d(si)); let m = 255.0 - fnan(d(si + 1.0)); let yy = 255.0 - fnan(d(si + 2.0)); let k = (255.0 - fnan(d(si + 3.0))) * (1.0 / 255.0);
            o.set(qi, ti32(c * k + 0.5) as f64); o.set(qi + 1.0, ti32(m * k + 0.5) as f64); o.set(qi + 2.0, ti32(yy * k + 0.5) as f64);
            o.set(qi + 3.0, 255.0 * (1.0 - got) + fnan(d(si + 4.0)) * got);
            i += 1.0;
        }
    }
    Ok(out)
}

/// `tiffOpen` de la app: la página más grande, decodificada, a RGBA y sobre blanco. Devuelve (w, h, RGBA opaco).
pub fn abrir(buf: &[u8]) -> Result<(usize, usize, Vec<u8>), String> {
    ALLOW2D.with(|a| a.set(None));
    LZW.with(|c| *c.borrow_mut() = None);
    let mut cuenta = 0;
    let mut ifds = decode(buf, &mut cuenta, 0).map_err(|e| e.0.to_string())?;
    // dim = t256[0] * t257[0] (0 si falta alguno); gana la mayor (la primera si empatan)
    let dim = |f: &Ifd| -> f64 { if f.has(256) && f.has(257) { jn(f.n(buf, 256, 0)) * jn(f.n(buf, 257, 0)) } else { 0.0 } };
    let mut best: Option<usize> = None;
    for (k, f) in ifds.iter().enumerate() { let d = dim(f); if d != 0.0 && !d.is_nan() && (best.is_none() || d > dim(&ifds[best.unwrap()])) { best = Some(k); } }
    let bi = best.ok_or("tiff")?;
    let mut datos: Cow<[u8]> = Cow::Borrowed(buf);
    let (w, h, dat) = decode_image(&mut datos, &mut ifds[bi]).map_err(|e| e.0.to_string())?;
    let rgba = to_rgba8(&datos, &ifds[bi], w, h, &dat).map_err(|e| e.0.to_string())?;
    // mk(w, h): un lienzo de w × h (canvas.width = w: ToUint32 al asignar; createImageData(w, bh) lanza con 0)
    if !(w >= 1.0 && h >= 1.0) || w.fract() != 0.0 || h.fract() != 0.0 || w > 32767.0 || h > 32767.0 || w * h > 268_435_456.0 { return Err("tiff".into()); }
    let (wu, hu) = (w as usize, h as usize);
    let mut out = vec![0u8; wu * hu * 4];
    for k in 0..wu * hu {
        let j = k * 4; let a = rgba.get(j + 3).map(|&x| x as f64).unwrap_or(f64::NAN) / 255.0;
        for c in 0..3 { out[j + c] = crate::formatos::u8_clamp(rgba.get(j + c).map(|&x| x as f64).unwrap_or(f64::NAN) * a + 255.0 * (1.0 - a)); }
        out[j + 3] = 255;
    }
    Ok((wu, hu, out))
}
