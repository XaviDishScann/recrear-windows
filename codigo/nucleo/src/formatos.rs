//! Fase 6: cada archivo se abre por lo que es (sus primeros bytes), no por su extensión, como `fmtSniff`, `FMT_GUIA`,
//! `fmtPSD` y `loadFile` de la app web (index.html). Literal: mismas pruebas en el mismo orden, mismos textos y las mismas
//! cuentas en coma flotante de 64 bits con el redondeo de Uint8ClampedArray (al par más cercano).
use regex::Regex;
use std::sync::OnceLock;

/// Lo que dice `fmtSniff`. `Corto` es su `null` (menos de 4 bytes): la app lo trata como una imagen cualquiera.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tipo { Corto, Pdf, Tiff, Gzip, Psd, Heic, Imagen, Jxl, Docx, Xlsx, Pptx, Odf, Office, Zip, Ole, Eps, Djvu, Svg }

impl Tipo {
    pub fn nombre(self) -> &'static str {
        match self { Tipo::Corto => "null", Tipo::Pdf => "pdf", Tipo::Tiff => "tiff", Tipo::Gzip => "gzip", Tipo::Psd => "psd", Tipo::Heic => "heic", Tipo::Imagen => "image",
            Tipo::Jxl => "jxl", Tipo::Docx => "docx", Tipo::Xlsx => "xlsx", Tipo::Pptx => "pptx", Tipo::Odf => "odf", Tipo::Office => "office", Tipo::Zip => "zip",
            Tipo::Ole => "ole", Tipo::Eps => "eps", Tipo::Djvu => "djvu", Tipo::Svg => "svg" }
    }
    /// El texto de FMT_GUIA (lo que hay que hacer con un archivo que no se puede abrir).
    pub fn guia(self) -> Option<&'static str> {
        Some(match self {
            Tipo::Docx => "es un documento de Word. Ábrelo y guárdalo como PDF (Archivo → Guardar como → PDF) y sube el PDF: así leo el texto, la fuente y la posición exactas de cada letra.",
            Tipo::Ole => "es un documento de Office antiguo (.doc, .xls o .ppt). Ábrelo y guárdalo como PDF (Archivo → Guardar como → PDF) y sube el PDF.",
            Tipo::Xlsx => "es una hoja de Excel. Para recrearla, guárdala como PDF (Archivo → Guardar como → PDF). Si son datos para hacer una tarjeta por fila, usa «Lotes» en el editor.",
            Tipo::Pptx => "es una presentación de PowerPoint. Guárdala como PDF (Archivo → Guardar como → PDF) y sube el PDF.",
            Tipo::Odf => "es un documento de LibreOffice. Expórtalo como PDF (Archivo → Exportar como PDF) y sube el PDF.",
            Tipo::Office => "es un documento de Office. Guárdalo como PDF y sube el PDF.",
            Tipo::Eps => "es un EPS o PostScript, que el navegador no sabe dibujar. Ábrelo en Illustrator, Inkscape o Vista Previa y guárdalo como PDF o SVG.",
            Tipo::Djvu => "es un DjVu, que el navegador no sabe abrir. Conviértelo a PDF o a PNG y súbelo.",
            Tipo::Jxl => "es un JPEG XL, que este navegador no abre. Expórtalo como PNG o JPG.",
            Tipo::Heic => "es una foto HEIC (iPhone), que este navegador no abre (Safari sí). En el iPhone, compártela como JPG o elige Ajustes → Cámara → Formatos → «Más compatible».",
            Tipo::Zip => "es un .zip. Descomprímelo y sube la imagen, el SVG o el PDF de dentro.",
            Tipo::Psd => "es un PSD sin imagen compuesta (guárdalo en Photoshop con «Maximizar compatibilidad») o en un modo de color que no leo. Expórtalo como PNG o PDF.",
            _ => return None,
        })
    }
}

/// `\s` de JavaScript (sin la bandera u): espacios Unicode, fines de línea y U+FEFF.
const JS_S: &str = r"[\t\n\x0B\x0C\r \x{A0}\x{1680}\x{2000}-\x{200A}\x{2028}\x{2029}\x{202F}\x{205F}\x{3000}\x{FEFF}]";
/// Un literal sin distinguir mayúsculas, como la bandera i de JavaScript sin u (solo ASCII: «ſ» no es «s», «K» no es «k»).
fn sin_caja(t: &str) -> String {
    t.chars().map(|c| if c.is_ascii_alphabetic() { format!("[{}{}]", c.to_ascii_lowercase(), c.to_ascii_uppercase()) } else { regex::escape(&c.to_string()) }).collect()
}
fn re_svg() -> &'static (Regex, Regex, Regex) {
    static R: OnceLock<(Regex, Regex, Regex)> = OnceLock::new();
    R.get_or_init(|| {
        let (s, xml, svg, doc) = (JS_S, sin_caja("xml"), sin_caja("svg"), sin_caja("DOCTYPE svg"));
        // /^<(\?xml[^>]*>\s*(<!--[\s\S]*?-->\s*)*)?(<!DOCTYPE svg[^>]*>\s*)?<svg[\s>]/i, tal cual (con su «^<» delante:
        // un «<svg» sin declaración XML no lo cumple, y la app lo trata como imagen)
        let a = format!(r"^<(?:\?{xml}[^>]*>{s}*(?:<!--(?s:.)*?-->{s}*)*)?(?:<!{doc}[^>]*>{s}*)?<{svg}(?:{s}|>)");
        let b = format!(r"^<\?{xml}");
        let c = format!(r"<{svg}(?:{s}|>)");
        (Regex::new(&a).unwrap(), Regex::new(&b).unwrap(), Regex::new(&c).unwrap())
    })
}

fn contiene(b: &[u8], t: &[u8], n: usize) -> bool { let l = b.len().min(n); l >= t.len() && b[..l].windows(t.len()).any(|w| w == t) }

/// `fmtSniff`: qué es el archivo, por sus primeros 4096 bytes.
pub fn sniff(todo: &[u8]) -> Tipo {
    let b = &todo[..todo.len().min(4096)];
    if b.len() < 4 { return Tipo::Corto; }
    let s = |i: usize, n: usize| -> &[u8] { let a = i.min(b.len()); &b[a..(i + n).min(b.len())] };
    if contiene(b, b"%PDF-", 1024) { return Tipo::Pdf; }
    if (b[0] == 0x49 && b[1] == 0x49 && b[2] == 42 && b[3] == 0) || (b[0] == 0x4D && b[1] == 0x4D && b[2] == 0 && b[3] == 42) || (b[0] == 0x49 && b[1] == 0x49 && b[2] == 43) { return Tipo::Tiff; }
    if b[0] == 0x1f && b[1] == 0x8b { return Tipo::Gzip; }
    if s(0, 4) == b"8BPS" { return Tipo::Psd; }
    if s(4, 4) == b"ftyp" {
        let br = s(8, 4);
        if [&b"heic"[..], b"heix", b"hevc", b"hevx", b"heim", b"heis", b"mif1", b"msf1"].contains(&br) { return Tipo::Heic; }
        if br == b"avif" || br == b"avis" { return Tipo::Imagen; }
    }
    if (b[0] == 0xff && b[1] == 0x0a) || s(4, 8) == b"JXL \r\n\x87\n" { return Tipo::Jxl; }
    if s(0, 4) == b"PK\x03\x04" {
        let has = |t: &[u8]| contiene(b, t, usize::MAX);
        return if has(b"word/") || has(b".docx") || has(b"wordprocessingml") { Tipo::Docx }
            else if has(b"xl/") || has(b"spreadsheetml") { Tipo::Xlsx }
            else if has(b"ppt/") || has(b"presentationml") { Tipo::Pptx }
            else if has(b"opendocument") || has(b"mimetypeapplication/vnd.oasis") { Tipo::Odf }
            else if has(b"[Content_Types].xml") { Tipo::Office } else { Tipo::Zip };
    }
    if b[0] == 0xd0 && b[1] == 0xcf && b[2] == 0x11 && b[3] == 0xe0 { return Tipo::Ole; }
    if s(0, 4) == b"%!PS" || (b[0] == 0xc5 && b[1] == 0xd0 && b[2] == 0xd3 && b[3] == 0xc6) { return Tipo::Eps; }
    if s(0, 8) == b"AT&TFORM" { return Tipo::Djvu; }
    // TextDecoder('utf-8') quita un BOM al principio; luego la app quita otro y los espacios (trimStart, que incluye U+FEFF)
    let txt = String::from_utf8_lossy(&b[..b.len().min(1024)]);
    let t = txt.strip_prefix('\u{FEFF}').unwrap_or(&txt);
    let t = t.strip_prefix('\u{FEFF}').unwrap_or(t);
    let es = |c: char| matches!(c, '\t' | '\n' | '\x0B' | '\x0C' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}');
    let head = t.trim_start_matches(es);
    let (a, x, v) = re_svg();
    if a.is_match(head) || (x.is_match(head) && v.is_match(head)) { return Tipo::Svg; }
    Tipo::Imagen
}

/// Uint8ClampedArray: recorta a 0..255 y redondea al par más cercano (ToUint8Clamp).
#[inline]
pub fn u8_clamp(v: f64) -> u8 {
    if v.is_nan() || v <= 0.0 { return 0; }
    if v >= 255.0 { return 255; }
    let f = v.floor(); let d = v - f;
    if d < 0.5 { f as u8 } else if d > 0.5 { f as u8 + 1 } else if (f as u8) % 2 == 0 { f as u8 } else { f as u8 + 1 }
}

struct Lector<'a> { b: &'a [u8] }
impl Lector<'_> {
    // DataView lanza RangeError fuera del búfer: aquí, None
    fn u16(&self, o: usize) -> Option<u32> { Some(u16::from_be_bytes(self.b.get(o..o + 2)?.try_into().ok()?) as u32) }
    fn i16(&self, o: usize) -> Option<i32> { Some(i16::from_be_bytes(self.b.get(o..o + 2)?.try_into().ok()?) as i32) }
    fn u32(&self, o: usize) -> Option<f64> { Some(u32::from_be_bytes(self.b.get(o..o + 4)?.try_into().ok()?) as f64) }
}

/// `fmtPSD`: la imagen compuesta de un PSD o PSB (8 y 16 bits; RGB, gris, bitmap, indexado y CMYK), sobre blanco.
/// None cuando la app devuelve null o lanza un error (en los dos casos dice FMT_GUIA.psd). Devuelve (w, h, RGBA opaco).
pub fn psd(buf: &[u8]) -> Option<(usize, usize, Vec<u8>)> {
    let v = Lector { b: buf };
    // los desplazamientos son números de JavaScript (pueden pasar de 2^32 en un PSB): f64, y se comprueban al leer
    let mut o: f64 = 4.0;
    let at = |x: f64| -> Option<usize> { if x >= 0.0 && x <= usize::MAX as f64 / 2.0 { Some(x as usize) } else { None } };
    let ver = v.u16(at(o)?)?; o += 2.0 + 6.0;
    let ch = v.u16(at(o)?)? as f64; o += 2.0;
    let h = v.u32(at(o)?)?; o += 4.0;
    let w = v.u32(at(o)?)?; o += 4.0;
    let dep = v.u16(at(o)?)?; o += 2.0;
    let mode = v.u16(at(o)?)?; o += 2.0;
    if !(ver == 1 || ver == 2) || w == 0.0 || h == 0.0 || w * h > 200e6 || ![1, 8, 16].contains(&dep) || ![0, 1, 2, 3, 4].contains(&mode) { return None; }
    let cm_len = v.u32(at(o)?)?; o += 4.0;
    // u8.subarray(o, o + 768): se recorta al final del búfer, no lanza
    let pal: Option<&[u8]> = if mode == 2 { let a = at(o)?.min(buf.len()); Some(&buf[a..(a + 768).min(buf.len())]) } else { None };
    o += cm_len;
    o += 4.0 + v.u32(at(o)?)?;
    let mut transp = false;
    if ver == 1 {
        let n = v.u32(at(o)?)?;
        if n >= 6.0 && v.u32(at(o + 4.0)?)? > 0.0 { transp = v.i16(at(o + 8.0)?)? < 0; }
        o += 4.0 + n;
    } else {
        let hi = v.u32(at(o)?)?; let lo = v.u32(at(o + 4.0)?)?; let n = hi * 4294967296.0 + lo;
        if n >= 10.0 && (v.u32(at(o + 8.0)?)? != 0.0 || v.u32(at(o + 12.0)?)? != 0.0) { transp = v.i16(at(o + 16.0)?)? < 0; }
        o += 8.0 + n;
    }
    let comp = v.u16(at(o)?)?; o += 2.0; if comp > 1 { return None; }
    let (wu, hu) = (w as usize, h as usize);
    let bpr = if dep == 1 { (wu + 7) >> 3 } else { wu * dep as usize / 8 };
    let nch: usize = if mode == 3 { 3 } else if mode == 4 { 4 } else { 1 };
    let mut planes: Vec<Vec<u8>> = Vec::new();
    let nplanos = (ch as usize).min(nch + 1);
    if comp == 1 {
        let mut cnt: Vec<usize> = Vec::with_capacity(ch as usize * hu);
        for _ in 0..(ch as usize * hu) { let c = if ver == 1 { v.u16(at(o)?)? as usize } else { v.u32(at(o)?)? as usize }; cnt.push(c); o += if ver == 1 { 2.0 } else { 4.0 }; }
        for c in 0..nplanos {
            let mut p = vec![0u8; bpr * hu];
            for y in 0..hu {
                // en JS, los bytes fuera del búfer leen undefined: las operaciones dan 0/NaN; se copia la regla tal cual
                let mut pp = at(o)?; let e = pp + cnt[c * hu + y]; let mut q = y * bpr; let fin = (y + 1) * bpr;
                while pp < e && q < fin {
                    let n = (buf.get(pp).copied().unwrap_or(0) as i8) as i32; pp += 1;
                    if n >= 0 {
                        // P.set(u8.subarray(p, p + n + 1), q): lanza RangeError si no cabe en P
                        let src = &buf[pp.min(buf.len())..(pp + n as usize + 1).min(buf.len())];
                        if q + src.len() > p.len() { return None; }
                        p[q..q + src.len()].copy_from_slice(src); q += n as usize + 1; pp += n as usize + 1;
                    } else if n != -128 {
                        // P.fill(u8[p], q, q + 1 - n): recorta al final; u8[p] fuera del búfer es undefined → 0
                        let val = buf.get(pp).copied().unwrap_or(0); let hasta = (q + (1 - n) as usize).min(p.len());
                        if q < hasta { p[q..hasta].fill(val); }
                        q += (1 - n) as usize; pp += 1;
                    }
                }
                o += cnt[c * hu + y] as f64;
            }
            planes.push(p);
        }
    } else {
        for _ in 0..nplanos { let a = at(o)?.min(buf.len()); planes.push(buf[a..(a + bpr * hu).min(buf.len())].to_vec()); o += (bpr * hu) as f64; }
    }
    if planes.len() < nch { return None; }
    // un plano corto (archivo cortado) lee undefined → NaN en JS → 0 en Uint8ClampedArray
    let at_p = |p: &Vec<u8>, i: usize| -> f64 { let k = if dep == 16 { i * 2 } else { i }; p.get(k).map(|&x| x as f64).unwrap_or(f64::NAN) };
    let alpha = if transp && planes.len() > nch { Some(&planes[nch]) } else { None };
    let mut d = vec![0u8; wu * hu * 4];
    for i in 0..wu * hu {
        let (r, g, bb): (f64, f64, f64);
        if mode == 3 { r = at_p(&planes[0], i); g = at_p(&planes[1], i); bb = at_p(&planes[2], i); }
        else if mode == 4 { let k = at_p(&planes[3], i) / 255.0; r = at_p(&planes[0], i) * k; g = at_p(&planes[1], i) * k; bb = at_p(&planes[2], i) * k; }
        else if mode == 0 {
            let (x, y) = (i % wu, i / wu);
            // planes[0][y*bpr + (x>>3)] >> (7 - (x&7)) & 1: undefined → 0
            let byte = planes[0].get(y * bpr + (x >> 3)).copied().unwrap_or(0);
            let v = if (byte >> (7 - (x & 7))) & 1 == 1 { 0.0 } else { 255.0 }; r = v; g = v; bb = v;
        }
        else if mode == 2 {
            let kf = at_p(&planes[0], i);
            let pal = pal.unwrap();
            let pv = |idx: f64| -> f64 { if idx.is_nan() { return f64::NAN; } pal.get(idx as usize).map(|&x| x as f64).unwrap_or(f64::NAN) };
            r = pv(kf); g = if kf.is_nan() { f64::NAN } else { pv(256.0 + kf) }; bb = if kf.is_nan() { f64::NAN } else { pv(512.0 + kf) };
        }
        else { let x = at_p(&planes[0], i); r = x; g = x; bb = x; }
        let a = match alpha { Some(p) => at_p(p, i) / 255.0, None => 1.0 };
        let j = i * 4;
        d[j] = u8_clamp(r * a + 255.0 * (1.0 - a)); d[j + 1] = u8_clamp(g * a + 255.0 * (1.0 - a)); d[j + 2] = u8_clamp(bb * a + 255.0 * (1.0 - a)); d[j + 3] = 255;
    }
    Some((wu, hu, d))
}

/// `fmtGunzip` + la prueba de `loadFile`: el SVG de dentro de un .svgz, o None si no lo es (o el gzip no es válido).
pub fn svgz(buf: &[u8]) -> Option<String> {
    use std::io::Read;
    let mut dec = flate2::bufread::GzDecoder::new(buf);
    let mut out = Vec::new();
    dec.read_to_end(&mut out).ok()?;
    // DecompressionStream no admite nada después del final del gzip
    if !dec.into_inner().is_empty() { return None; }
    let txt = String::from_utf8_lossy(&out).into_owned();
    let txt = txt.strip_prefix('\u{FEFF}').map(|s| s.to_string()).unwrap_or(txt);
    let cab: String = txt.encode_utf16().take(4096).collect::<Vec<u16>>().iter().map(|&u| char::from_u32(u as u32).unwrap_or('\u{FFFD}')).collect();
    let (_, _, v) = re_svg();
    if v.is_match(&cab) { Some(txt) } else { None }
}
