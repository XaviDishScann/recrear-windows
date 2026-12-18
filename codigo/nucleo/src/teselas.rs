//! `srcTile` del motor anterior: la imagen dibujada con `drawImage` en un lienzo blanco de otra escala, como Chrome 153.
//! Chrome dibuja con el sombreador «legacy» de Skia (SkBitmapProcState: lineal + mip más cercano, pesos de 4 bits y
//! truncado). Ni skia-safe ni otra librería exponen ese camino (todas usan el raster pipeline, que redondea), así que se
//! reproduce aquí, siguiendo el código de Skia chrome/m153 paso a paso, con la misma aritmética de float y de punto fijo.

/// Una imagen premultiplicada RGBA8 (el orden de canales da igual: todo es por canal).
#[derive(Clone)]
pub struct Px { pub w: usize, pub h: usize, pub d: Vec<u8> }

/// SkMipmap::Build con el HQDownSampler de 8888: cada nivel sale del anterior con filtros 2/3 tomas y desplazamiento.
pub fn mips(base: &Px) -> Vec<Px> {
    let mayor = base.w.max(base.h);
    if mayor < 2 { return vec![]; }
    let n = 31 - (mayor as u32).leading_zeros() as usize; // SkPrevLog2
    let mut v: Vec<Px> = Vec::with_capacity(n);
    for i in 0..n {
        let src = if i == 0 { base } else { &v[i - 1] };
        let (w, h) = ((src.w >> 1).max(1), (src.h >> 1).max(1));
        let mut d = vec![0u8; w * h * 4];
        let (sw, sh) = (src.w, src.h);
        // ancho y alto de la ventana de cada píxel destino: 1, 2 o 3
        let tx = if sw & 1 == 1 { if sw == 1 { 1 } else { 3 } } else { 2 };
        let ty = if sh & 1 == 1 { if sh == 1 { 1 } else { 3 } } else { 2 };
        let pesos = |t: usize| -> &'static [u32] { match t { 1 => &[1], 2 => &[1, 1], _ => &[1, 2, 1] } };
        let (wx, wy) = (pesos(tx), pesos(ty));
        let desp = match (tx, ty) { (1, 2) | (2, 1) => 1, (1, 3) | (3, 1) | (2, 2) => 2, (2, 3) | (3, 2) => 3, (3, 3) => 4, _ => 0 };
        for y in 0..h {
            for x in 0..w {
                let mut s = [0u32; 4];
                for (j, &pj) in wy.iter().enumerate() {
                    let fila = (2 * y + j) * sw;
                    for (i2, &pi) in wx.iter().enumerate() {
                        let o = (fila + 2 * x + i2) * 4;
                        for c in 0..4 { s[c] += src.d[o + c] as u32 * pi * pj; }
                    }
                }
                let o = (y * w + x) * 4;
                // skvx::cast<uint8_t> trunca el u16: los valores ya caben
                for c in 0..4 { d[o + c] = (s[c] >> desp) as u8; }
            }
        }
        v.push(Px { w, h, d });
    }
    v
}

#[inline] fn a3232(x: f32) -> i64 {
    // SkFloatToFixed3232: x·2³² saturado a int64 (truncado)
    let v = x as f64 * 4294967296.0;
    if v >= 9.223372036854775807e18 { i64::MAX } else if v <= -9.223372036854775808e18 { i64::MIN } else { v as i64 }
}
#[inline] fn sat_fixed(x: i64) -> i32 {
    // sk_fixed3232_saturate2fixed
    let mut x = x;
    if (x >> 32) >= i16::MAX as i64 { x = (i16::MAX as i64) << 32; }
    if (x >> 32) <= i16::MIN as i64 { x = (0xFFFF8000u64 as i64) << 32; }
    (x >> 16) as i32
}
#[inline] fn pack(f: i32, max: i32) -> (usize, usize, u32) {
    let t = |v: i32| (v >> 16).clamp(0, max) as usize;
    (t(f), t(f.wrapping_add(1 << 16)), ((f >> 12) & 0xF) as u32)
}

#[inline] fn redondea_f(x: f32) -> i64 { (x + 0.5f32).floor() as i64 } // SkScalarRoundToInt

/// MipMapUtil::ScaleAxisToMipLevel de cc: tamaño del nivel redondeado hacia arriba.
fn eje_cc(n: usize, l: usize) -> usize { if l == 0 { n } else { ((n + (1 << l) - 1) >> l).max(1) } }
/// MipMapUtil::GetLevelForSize de cc.
fn nivel_cc(w: usize, h: usize, tw: usize, th: usize) -> usize {
    let (mut nw, mut nh) = (w, h);
    let mut l = 0;
    loop {
        let (mw, mh) = (nw, nh);
        nh = eje_cc(h, l + 1); nw = eje_cc(w, l + 1);
        if nh < th || nw < tw { return l; }
        if mh == 1 && mw == 1 { return l; }
        l += 1;
    }
}

/// SkPixmap::scalePixels(destino, lineal + mip más cercano) de Chrome: el nivel lo elige SkMipmap::ComputeLevel con la
/// media geométrica de las escalas (Chrome compila Skia con SK_SUPPORT_LEGACY_ANISOTROPIC_MIPMAP_SCALE) y el dibujo
/// lo hace el raster pipeline con modo Src y la matriz inversa que calcula Skia.
fn escalar_cc(img: &Px, mp: &[Px], tw: usize, th: usize) -> Px {
    let sx = tw as f32 / img.w as f32; let sy = th as f32 / img.h as f32; // RectToRect
    let (isx, isy) = (1.0f32 / sx, 1.0f32 / sy);
    let g = ((1.0f32 / isx) * (1.0f32 / isy)).sqrt();
    let mut n = 0usize;
    if g < 1.0 && g > 0.0 {
        let l = (-g.log2() - 0.5f32).max(0.0);
        if l > 0.0 { n = (l + 0.5f32).floor() as usize; }
    }
    let (src, ax, ay) = if n > 0 && n <= mp.len() { let p = &mp[n - 1]; (p, p.w as f32 / img.w as f32, p.h as f32 / img.h as f32) } else { (img, 1.0, 1.0) };
    // matriz inversa que usa Skia: escala del nivel ∘ inversa de RectToRect (traslaciones nulas)
    let (tsx, tsy) = if n > 0 && n <= mp.len() { (ax * isx, ay * isy) } else { (isx, isy) };
    bilerp_lowp(src, [tsx, tsy, 0.0, 0.0], tw, th)
}

/// El raster pipeline «lowp» de Skia chrome/m153 para este dibujo: seed_shader, matrix_scale_translate,
/// bilerp_clamp_8888 (punto fijo Q15 con _mm256_mulhrs_epi16) y store_8888. Se escribe aquí porque la Skia de
/// skia-safe (m159) usa otra etapa (bilerp_clamp_8888_uniform_y) que redondea distinto en algunos píxeles.
fn bilerp_lowp(src: &Px, m: [f32; 4], tw: usize, th: usize) -> Px {
    // (con o sin FMA en mad y en la cuantización da lo mismo en todas las capturas; se deja como en el código fuente)
    let mad = |f: f32, mm: f32, a: f32| -> f32 { a + f * mm };
    let q = |v: f32| -> i32 { ((65536.0f32 * v + 0.5).floor() as i32).wrapping_sub(32768) };
    #[inline] fn mulhrs(a: i16, b: i16) -> i16 { (((a as i32) * (b as i32) + (1 << 14)) >> 15) as i16 }
    let (w1, h1) = (src.w as i32 - 1, src.h as i32 - 1);
    let mut d = vec![0u8; tw * th * 4];
    for dy in 0..th {
        let y = mad(dy as f32 + 0.5, m[1], m[3]);
        let qy = q(y); let sy = qy >> 16; let ty = (qy ^ 0x8000) as i16;
        let (y0, y1) = (sy.clamp(0, h1) as usize, (sy + 1).clamp(0, h1) as usize);
        for dx in 0..tw {
            let x = mad(dx as f32 + 0.5, m[0], m[2]);
            let qx = q(x); let sx = qx >> 16; let tx = (qx ^ 0x8000) as i16;
            let (x0, x1) = (sx.clamp(0, w1) as usize, (sx + 1).clamp(0, w1) as usize);
            let o = (dy * tw + dx) * 4;
            for c in 0..4 {
                let px = |yy: usize, xx: usize| src.d[(yy * src.w + xx) * 4 + c] as u16;
                let lx = |l: u16, r: u16| -> u16 {
                    let width = (r.wrapping_sub(l) as i16).wrapping_shl(7);
                    let middle = r.wrapping_add(l).wrapping_shl(7);
                    middle.wrapping_add(mulhrs(tx, width) as u16).wrapping_add(1) >> 1
                };
                let top = lx(px(y0, x0), px(y0, x1)); let bot = lx(px(y1, x0), px(y1, x1));
                let width = (bot as i16).wrapping_sub(top as i16);
                let blend = bot.wrapping_add(top).wrapping_add(mulhrs(ty, width) as u16).wrapping_add(0x80);
                d[o + c] = (blend >> 8) as u8;
            }
        }
    }
    Px { w: tw, h: th, d }
}

fn legado(pm: &Px, m: &mut [f32; 4], cw: usize, ch: usize) -> Vec<u8> {
    // casi sin escala → traslación pura (just_trans_general)
    let es_trasl = m[0] == 1.0 && m[1] == 1.0;
    if !es_trasl {
        let (fsx, fsy) = (1.0f32 / m[0], 1.0f32 / m[1]);
        let (ftx, fty) = (-m[2] * fsx, -m[3] * fsy);
        let tol = 1.0f32 / 32768.0;
        if (fsx - 1.0).abs() <= tol && (fsy - 1.0).abs() <= tol { *m = [1.0, 1.0, -ftx, -fty]; }
    }
    let trasl = m[0] == 1.0 && m[1] == 1.0;
    let integral = trasl && ((m[2] - (m[2] + 0.5).floor()).abs() <= 1.0 / 256.0) && ((m[3] - (m[3] + 0.5).floor()).abs() <= 1.0 / 256.0);
    let bilerp = !integral && pm.w < (1 << 14) && pm.h < (1 << 14);
    let (pw, ph) = (pm.w as i32, pm.h as i32);
    let mut out = vec![255u8; cw * ch * 4];
    let dx = a3232(m[0]);
    for y in 0..ch {
        let mut x0 = 0usize;
        // el sombreador procesa la fila en trozos de 127 píxeles y recalcula el punto de partida en cada uno
        while x0 < cw {
            let n = (cw - x0).min(127);
            let px = (x0 as f32 + 0.5) * m[0] + m[2];
            let py = (y as f32 + 0.5) * m[1] + m[3];
            if bilerp {
                let fy = sat_fixed(a3232(py).wrapping_sub(0x8000i64 << 16));
                let (y0, y1, wy) = pack(fy, ph - 1);
                let mut fx = a3232(px).wrapping_sub(0x8000i64 << 16);
                let (r0, r1) = (y0 * pm.w, y1 * pm.w);
                for i in 0..n {
                    let (xa, xb, wx) = pack(sat_fixed(fx), pw - 1);
                    let o = ((y * cw) + x0 + i) * 4;
                    let mut s = [0u32; 4];
                    for c in 0..4 {
                        let a = pm.d[(r0 + xa) * 4 + c] as u32; let b = pm.d[(r0 + xb) * 4 + c] as u32;
                        let cc = pm.d[(r1 + xa) * 4 + c] as u32; let d = pm.d[(r1 + xb) * 4 + c] as u32;
                        let top = a * (16 - wx) + b * wx; let bot = cc * (16 - wx) + d * wx;
                        s[c] = (top * (16 - wy) + bot * wy) >> 8;
                    }
                    poner(&mut out[o..o + 4], s);
                    fx = fx.wrapping_add(dx);
                }
            } else {
                // sin filtro: la traslación entera (o casi) toma cada píxel tal cual (sesgo de 1/65536 hacia abajo)
                let fy = sat_fixed(a3232(py).wrapping_sub(1i64 << 16));
                let yy = (fy >> 16).clamp(0, ph - 1) as usize;
                let mut fx = a3232(px).wrapping_sub(1i64 << 16);
                for i in 0..n {
                    let xx = (sat_fixed(fx) >> 16).clamp(0, pw - 1) as usize;
                    let o = ((y * cw) + x0 + i) * 4; let q = (yy * pm.w + xx) * 4;
                    let s = [pm.d[q] as u32, pm.d[q + 1] as u32, pm.d[q + 2] as u32, pm.d[q + 3] as u32];
                    poner(&mut out[o..o + 4], s);
                    fx = fx.wrapping_add(dx);
                }
            }
            x0 += n;
        }
    }
    out
}

/// src-over sobre blanco (S32A_Opaque_BlitRow32): dst = src + (255·(256 − a)) >> 8.
#[inline] fn poner(o: &mut [u8], s: [u32; 4]) {
    let a = s[3];
    if a == 255 { for c in 0..3 { o[c] = s[c] as u8; } o[3] = 255; return; }
    let k = (255 * (256 - a)) >> 8;
    for c in 0..3 { o[c] = (s[c] + k).min(255) as u8; }
    o[3] = (a + k).min(255) as u8;
}

/// La caché de decodificación de cc (SoftwareImageDecodeCache) para una imagen, como la usa el lienzo de Chrome:
/// cada nivel de mip que se dibuja queda guardado y el siguiente nivel que haga falta se escala desde el guardado más
/// pequeño que lo cubra (FindCachedCandidate), o se decodifica a escala si Blink lo admite justo a ese tamaño, o se
/// escala desde la decodificación original. Así el resultado depende de qué se dibujó antes, igual que en Chrome; la
/// app web dibuja siempre lo mismo en el mismo orden, así que la secuencia es determinista.
pub struct CacheCc {
    pub img: Px,
    mp: Vec<Px>,
    jpeg: Option<Vec<u8>>,
    tamanos: Vec<(usize, usize)>,
    original: bool,
    niveles: std::collections::BTreeMap<(usize, usize), Px>,
    /// JPG con mapa de ganancia (Ultra HDR): Chrome lo pinta con skia::DrawGainmapImageRect.
    gainmap: bool,
    /// Orientación EXIF (1..8). `img` queda tal como está guardada en el archivo, sin girar, igual que la decodifica
    /// Blink; el giro va en la matriz del dibujo (BitmapImage::Draw). `dw × dh` es el tamaño ya girado.
    ori: u16,
    pub dw: usize,
    pub dh: usize,
}

#[derive(Clone, Copy, Debug)]
struct Rf { l: f32, t: f32, r: f32, b: f32 }
impl Rf {
    fn w(&self) -> f32 { self.r - self.l }
    fn h(&self) -> f32 { self.b - self.t }
    fn vacio(&self) -> bool { !(self.l < self.r && self.t < self.b) }
    /// SkRect::intersect: si no se cortan, queda igual.
    fn cortar(&mut self, o: &Rf) { let (l, t, r, b) = (self.l.max(o.l), self.t.max(o.t), self.r.min(o.r), self.b.min(o.b)); if l < r && t < b { *self = Rf { l, t, r, b }; } }
}
/// skia::ScaleSkRectProportional
fn proporcional(salida: &Rf, entrada: &Rf, r: &Rf) -> Rf {
    let (kx, ky) = (salida.w() / entrada.w(), salida.h() / entrada.h());
    Rf { l: (r.l - entrada.l) * kx + salida.l, t: (r.t - entrada.t) * ky + salida.t, r: (r.r - entrada.r) * kx + salida.r, b: (r.b - entrada.b) * ky + salida.b }
}
/// Matriz de escala y traslación [sx, sy, tx, ty] → su inversa como SkMatrix::invert.
fn invertir(m: [f32; 4]) -> [f32; 4] {
    if m[0] == 1.0 && m[1] == 1.0 { return [1.0, 1.0, -m[2], -m[3]]; }
    let (isx, isy) = (1.0f32 / m[0], 1.0f32 / m[1]);
    [isx, isy, -m[2] * isx, -m[3] * isy]
}

/// ¿JPG con mapa de ganancia que Chrome aplica? (MPF con segunda imagen y XMP hdrgm en la base, base SDR)
pub fn jpeg_con_gainmap(b: &[u8]) -> bool {
    let mut i = 2usize; let (mut mpf, mut hdrgm, mut base_hdr) = (false, false, false);
    while i + 4 <= b.len() && b[i] == 0xFF {
        let m = b[i + 1];
        if m == 0xD8 || m == 0x01 || (0xD0..=0xD7).contains(&m) { i += 2; continue; }
        let l = u16::from_be_bytes([b[i + 2], b[i + 3]]) as usize;
        if m == 0xDA || l < 2 || i + 2 + l > b.len() { break; }
        let seg = &b[i + 4..i + 2 + l];
        if m == 0xE2 && seg.starts_with(b"MPF\0") { mpf = true; }
        if m == 0xE1 && seg.starts_with(b"http://ns.adobe.com/xap/1.0/\0") {
            let t = &seg[29..];
            let tiene = |p: &[u8]| t.windows(p.len()).any(|w| w == p);
            if tiene(b"hdrgm:Version") { hdrgm = true; }
            if tiene(b"hdrgm:BaseRenditionIsHDR=\"True\"") { base_hdr = true; }
        }
        i += 2 + l;
    }
    mpf && hdrgm && !base_hdr
}

/// Deshace la orientación EXIF que el lector ya aplicó (la inversa exacta de `chrome_dec::orientar`).
fn desorientar(p: Px, o: u16) -> Px {
    if o <= 1 || o > 8 { return p; }
    let (nw, nh) = (p.w, p.h);
    let (w, h) = if o >= 5 { (nh, nw) } else { (nw, nh) };
    let mut d = vec![0u8; p.d.len()];
    for y in 0..nh { for x in 0..nw {
        let (sx, sy) = match o {
            2 => (w - 1 - x, y), 3 => (w - 1 - x, h - 1 - y), 4 => (x, h - 1 - y),
            5 => (y, x), 6 => (y, h - 1 - x), 7 => (w - 1 - y, h - 1 - x), _ => (w - 1 - y, x) };
        let (a, b) = ((y * nw + x) * 4, (sy * w + sx) * 4); d[b..b + 4].copy_from_slice(&p.d[a..a + 4]);
    } }
    Px { w, h, d }
}

/// ImageOrientation::TransformFromDefault(tamaño ya girado) de Blink como (a, b, c, d, e, f):
/// x' = a·x + c·y + e, y' = b·x + d·y + f.
fn desde_orientacion(o: u16, w: f32, h: f32) -> [f32; 6] {
    match o {
        2 => [-1.0, 0.0, 0.0, 1.0, w, 0.0], 3 => [-1.0, 0.0, 0.0, -1.0, w, h], 4 => [1.0, 0.0, 0.0, -1.0, 0.0, h],
        5 => [0.0, 1.0, 1.0, 0.0, 0.0, 0.0], 6 => [0.0, 1.0, -1.0, 0.0, w, 0.0], 7 => [0.0, -1.0, -1.0, 0.0, w, h],
        8 => [0.0, -1.0, 1.0, 0.0, 0.0, h], _ => [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
    }
}

/// muladdmul de SkMatrix: a·b + c·d en double, redondeado a float una vez.
#[inline] fn mam(a: f32, b: f32, c: f32, d: f32) -> f32 { (a as f64 * b as f64 + c as f64 * d as f64) as f32 }

/// SkMatrix::invert para una matriz afín [sx, kx, tx, ky, sy, ty] (fila mayor) con giro: determinante en double.
fn invertir_afin(m: [f32; 6]) -> Option<[f32; 6]> {
    let (s0, s1, s2, s3, s4, s5) = (m[0] as f64, m[1] as f64, m[2] as f64, m[3] as f64, m[4] as f64, m[5] as f64);
    let det = s0 * s4 - s1 * s3;
    let tol = 1.0f32 / 4096.0;
    if (det as f32).abs() <= tol * tol * tol { return None; }
    let k = 1.0 / det;
    Some([(s4 * k) as f32, (-s1 * k) as f32, ((s1 * s5 - s4 * s2) * k) as f32,
          (-s3 * k) as f32, (s0 * k) as f32, ((s3 * s2 - s0 * s5) * k) as f32])
}

/// El raster pipeline «lowp» con matrix_2x3 (seed_shader, matrix_2x3, bilerp_clamp_8888): es lo que usa Chrome
/// en x86 cuando la matriz gira, porque el sombreador legacy no tiene muestreo afín ahí (S32_alpha_D32_filter_DXDY
/// solo existe en NEON). Sin FMA: con FMA no coincide con Chrome (comprobado en las 3 fotos giradas del corpus).
fn bilerp_afin(src: &Px, m: [f32; 6], tw: usize, th: usize) -> Vec<u8> {
    let mad = |f: f32, mm: f32, a: f32| -> f32 { a + f * mm };
    let q = |v: f32| -> i32 { ((65536.0f32 * v + 0.5).floor() as i32).wrapping_sub(32768) };
    #[inline] fn mulhrs(a: i16, b: i16) -> i16 { (((a as i32) * (b as i32) + (1 << 14)) >> 15) as i16 }
    let (w1, h1) = (src.w as i32 - 1, src.h as i32 - 1);
    let mut d = vec![0u8; tw * th * 4];
    for dy in 0..th {
        let yf = dy as f32 + 0.5;
        for dx in 0..tw {
            let xf = dx as f32 + 0.5;
            let x = mad(xf, m[0], mad(yf, m[1], m[2]));
            let y = mad(xf, m[3], mad(yf, m[4], m[5]));
            let qx = q(x); let sx = qx >> 16; let tx = (qx ^ 0x8000) as i16;
            let qy = q(y); let sy = qy >> 16; let ty = (qy ^ 0x8000) as i16;
            let (x0, x1) = (sx.clamp(0, w1) as usize, (sx + 1).clamp(0, w1) as usize);
            let (y0, y1) = (sy.clamp(0, h1) as usize, (sy + 1).clamp(0, h1) as usize);
            let o = (dy * tw + dx) * 4;
            for c in 0..4 {
                let px = |yy: usize, xx: usize| src.d[(yy * src.w + xx) * 4 + c] as u16;
                let lx = |l: u16, r: u16| -> u16 {
                    let width = (r.wrapping_sub(l) as i16).wrapping_shl(7);
                    let middle = r.wrapping_add(l).wrapping_shl(7);
                    middle.wrapping_add(mulhrs(tx, width) as u16).wrapping_add(1) >> 1
                };
                let top = lx(px(y0, x0), px(y0, x1)); let bot = lx(px(y1, x0), px(y1, x1));
                let width = (bot as i16).wrapping_sub(top as i16);
                let blend = bot.wrapping_add(top).wrapping_add(mulhrs(ty, width) as u16).wrapping_add(0x80);
                d[o + c] = (blend >> 8) as u8;
            }
        }
    }
    d
}

impl CacheCc {
    /// `img` premultiplicada; `jpeg` = bytes del archivo si es un JPG (para la decodificación a escala de Blink).
    /// `ori` = orientación EXIF que ya trae aplicada `img`.
    pub fn nueva(img: Px, jpeg: Option<Vec<u8>>, ori: u16) -> CacheCc {
        let ori = if (2..=8).contains(&ori) { ori } else { 1 };
        let (dw, dh) = (img.w, img.h);
        let img = desorientar(img, ori);
        let mp = mips(&img);
        let tamanos = jpeg.as_deref().map(crate::chrome_dec::jpeg_tamanos).unwrap_or_default();
        let gainmap = ori == 1 && jpeg.as_deref().map(jpeg_con_gainmap).unwrap_or(false);
        CacheCc { img, mp, jpeg, tamanos, original: false, niveles: Default::default(), gainmap, ori, dw, dh }
    }

    /// Nivel `l` de cc (tamaño redondeado hacia arriba); lo crea y guarda si no está.
    fn nivel(&mut self, l: usize) -> (usize, usize) {
        let (lw, lh) = (eje_cc(self.img.w, l), eje_cc(self.img.h, l));
        if self.niveles.contains_key(&(lw, lh)) { return (lw, lh); }
        // candidato: el guardado más pequeño (por ancho y luego alto) que cubra el tamaño pedido; la decodificación
        // original cuenta como uno más si ya se hizo
        let completo = (self.img.w, self.img.h);
        let cand = self.niveles.keys().copied().chain(self.original.then_some(completo))
            .filter(|&(w, h)| w >= lw && h >= lh).min_by_key(|&(w, h)| (w, h));
        let px = match cand {
            Some(c) if c != completo => { let p = &self.niveles[&c]; let pm = mips(p); escalar_cc(p, &pm, lw, lh) }
            Some(_) => escalar_cc(&self.img, &self.mp, lw, lh),
            None => {
                // sin candidato: decodificar a escala si Blink admite justo ese tamaño; si no, decodificar el original
                let i = self.tamanos.iter().position(|&(w, h)| w >= lw && h >= lh).filter(|&i| self.tamanos[i] == (lw, lh));
                let ori = self.ori;
                let directo = i.and_then(|i| self.jpeg.as_deref().and_then(|b| crate::chrome_dec::jpeg_escala(b, i as i32 + 1)))
                    .map(|(w, h, d)| desorientar(Px { w, h, d }, ori)).filter(|p| (p.w, p.h) == (lw, lh));
                match directo { Some(p) => p, None => { self.original = true; escalar_cc(&self.img, &self.mp, lw, lh) } }
            }
        };
        self.niveles.insert((lw, lh), px);
        (lw, lh)
    }

    /// `drawImage(img, 0, 0, W, H)` con `setTransform(sx, 0, 0, sy, tx, ty)` en un lienzo `cw×ch` blanco.
    pub fn dibujar(&mut self, sx: f64, sy: f64, tx: f64, ty: f64, cw: usize, ch: usize) -> Vec<u8> {
        let (sxf, syf, txf, tyf) = (sx as f32, sy as f32, tx as f32, ty as f32);
        if self.ori != 1 { return self.dibujar_girada(sxf, syf, txf, tyf, cw, ch); }
        let tw = redondea_f((self.img.w as f32 * sxf).abs()) as usize; let th = redondea_f((self.img.h as f32 * syf).abs()) as usize;
        let l = if tw == 0 || th == 0 { 0 } else { nivel_cc(self.img.w, self.img.h, tw, th) };
        if self.gainmap { return self.dibujar_gainmap(sxf, syf, txf, tyf, l, cw, ch); }
        let mut m;
        let pm = if l == 0 {
            self.original = true;
            m = [1.0f32 / sxf, 1.0f32 / syf, 0.0, 0.0]; m[2] = -txf * m[0]; m[3] = -tyf * m[1];
            &self.img
        } else {
            let (lw, lh) = self.nivel(l);
            let (ax, ay) = (lw as f32 / self.img.w as f32, lh as f32 / self.img.h as f32);
            let (aw, ah) = (self.img.w as f32 * ax, self.img.h as f32 * ay);
            let (msx, msy) = (sxf * (self.img.w as f32 / aw), syf * (self.img.h as f32 / ah));
            let (mtx, mty) = (sxf * 0.0 + txf, syf * 0.0 + tyf);
            let (isx, isy) = (1.0f32 / msx, 1.0f32 / msy);
            m = [isx, isy, -mtx * isx, -mty * isy];
            &self.niveles[&(lw, lh)]
        };
        legado(pm, &mut m, cw, ch)
    }

    /// Camino de skia::DrawGainmapImageRect (con la cabecera HDR a 1 solo se pinta la base): recorta el destino
    /// a lo visible, pinta un subconjunto de la imagen con una matriz local y muestrea dentro de ese subconjunto.
    fn dibujar_gainmap(&mut self, sxf: f32, syf: f32, txf: f32, tyf: f32, l: usize, cw: usize, ch: usize) -> Vec<u8> {
        let (iw, ih) = (self.img.w as f32, self.img.h as f32);
        let (lw, lh) = if l == 0 { self.original = true; (self.img.w, self.img.h) } else { self.nivel(l) };
        let (ax, ay) = (lw as f32 / iw, lh as f32 / ih);
        let dst = Rf { l: 0.0, t: 0.0, r: iw, b: ih };
        let adj = if l == 0 { dst } else { Rf { l: 0.0, t: 0.0, r: iw * ax, b: ih * ay } };
        let ctm = [sxf, syf, txf, tyf];
        let inv = invertir(ctm);
        let (x0, x1) = (0.0 * inv[0] + inv[2], cw as f32 * inv[0] + inv[2]);
        let (y0, y1) = (0.0 * inv[1] + inv[3], ch as f32 * inv[1] + inv[3]);
        let clip = Rf { l: x0.min(x1), t: y0.min(y1), r: x0.max(x1), b: y0.max(y1) };
        let mut rc = dst; rc.cortar(&clip);
        let base = proporcional(&adj, &dst, &rc);
        let (tw, th) = (rc.w(), rc.h());
        let mut td = Rf { l: rc.l + 0.0 * tw, t: rc.t + 0.0 * th, r: rc.l + 1.0 * tw, b: rc.t + 1.0 * th }; td.cortar(&rc);
        let s0 = proporcional(&base, &rc, &td);
        let (sl, st, sr, sb) = (s0.l.floor() as i64, s0.t.floor() as i64, s0.r.ceil() as i64, s0.b.ceil() as i64);
        let (sl, st, sr, sb) = (sl.max(0), st.max(0), sr.min(lw as i64), sb.min(lh as i64));
        let mut lienzo = vec![255u8; cw * ch * 4];
        if !(sl < sr && st < sb) { return lienzo; }
        let (sw, sh) = ((sr - sl) as usize, (sb - st) as usize);
        let s1 = proporcional(&Rf { l: 0.0, t: 0.0, r: sw as f32, b: sh as f32 }, &Rf { l: sl as f32, t: st as f32, r: sr as f32, b: sb as f32 }, &s0);
        // RectToRectOrIdentity(s1 → td)
        let loc = if s1.vacio() { [1.0, 1.0, 0.0, 0.0] } else {
            let (kx, ky) = (td.w() / s1.w(), td.h() / s1.h());
            [kx, ky, td.l - s1.l * kx, td.t - s1.t * ky]
        };
        // SkMatrix::setConcat(ctm, loc)
        let total = if loc == [1.0, 1.0, 0.0, 0.0] { ctm } else { [ctm[0] * loc[0], ctm[1] * loc[1], ctm[0] * loc[2] + ctm[2], ctm[1] * loc[3] + ctm[3]] };
        let mut m = invertir(total);
        let fuente = if l == 0 { &self.img } else { &self.niveles[&(lw, lh)] };
        let mut sub = Px { w: sw, h: sh, d: vec![0u8; sw * sh * 4] };
        for y in 0..sh { let o = ((st as usize + y) * fuente.w + sl as usize) * 4; sub.d[y * sw * 4..(y + 1) * sw * 4].copy_from_slice(&fuente.d[o..o + sw * 4]); }
        // drawRect(td) sin antialias: el rectángulo del dispositivo se redondea; fuera queda el blanco del lienzo
        let (dl, dt) = ((td.l * ctm[0] + ctm[2]), (td.t * ctm[1] + ctm[3]));
        let (dr, db) = ((td.r * ctm[0] + ctm[2]), (td.b * ctm[1] + ctm[3]));
        let r = |v: f32| (v + 0.5).floor() as i64;
        let (il, it, ir, ib) = (r(dl.min(dr)).max(0) as usize, r(dt.min(db)).max(0) as usize, (r(dl.max(dr)).max(0) as usize).min(cw), (r(dt.max(db)).max(0) as usize).min(ch));
        let dibujo = legado(&sub, &mut m, cw, ch);
        for y in it..ib { let a = (y * cw + il) * 4; let b = (y * cw + ir.max(il)) * 4; lienzo[a..b].copy_from_slice(&dibujo[a..b]); }
        lienzo
    }

    /// Imagen con giro EXIF: BitmapImage::Draw añade TransformFromDefault a la matriz del lienzo y dibuja la imagen
    /// sin girar en el destino traspuesto; cc elige el nivel con las escalas de cada eje de la imagen guardada.
    fn dibujar_girada(&mut self, sxf: f32, syf: f32, txf: f32, tyf: f32, cw: usize, ch: usize) -> Vec<u8> {
        let (ws, hs) = (self.img.w, self.img.h);
        let o = desde_orientacion(self.ori, self.dw as f32, self.dh as f32);
        // SkM44::setConcat(CTM, O) con la CTM de setTransform (sin sesgo): columnas exactas salvo la traslación
        let p = [sxf * o[0], sxf * o[2], sxf * o[4] + txf, syf * o[1], syf * o[3], syf * o[5] + tyf];
        let ex = (p[0] * p[0] + p[3] * p[3]).sqrt(); let ey = (p[1] * p[1] + p[4] * p[4]).sqrt();
        let tw = redondea_f(ws as f32 * ex) as usize; let th = redondea_f(hs as f32 * ey) as usize;
        let l = if tw == 0 || th == 0 { 0 } else { nivel_cc(ws, hs, tw, th) };
        let (lw, lh) = if l == 0 { self.original = true; (ws, hs) } else { self.nivel(l) };
        // RectToRect(origen ajustado al nivel → destino traspuesto) y SkMatrix::setConcat(total, local)
        let t = if l == 0 { p } else {
            let (ax, ay) = (lw as f32 / ws as f32, lh as f32 / hs as f32);
            let (kx, ky) = (ws as f32 / (ws as f32 * ax), hs as f32 / (hs as f32 * ay));
            if p[1] == 0.0 && p[3] == 0.0 { [p[0] * kx, 0.0, p[0] * 0.0 + p[2], 0.0, p[4] * ky, p[4] * 0.0 + p[5]] }
            else { [mam(p[0], kx, p[1], 0.0), mam(p[0], 0.0, p[1], ky), mam(p[0], 0.0, p[1], 0.0) + p[2],
                    mam(p[3], kx, p[4], 0.0), mam(p[3], 0.0, p[4], ky), mam(p[3], 0.0, p[4], 0.0) + p[5]] }
        };
        let fuente = if l == 0 { &self.img } else { &self.niveles[&(lw, lh)] };
        if t[1] == 0.0 && t[3] == 0.0 {
            // espejos: sigue siendo escala y traslación, así que va por el sombreador legacy
            let mut m = invertir([t[0], t[4], t[2], t[5]]);
            return legado(fuente, &mut m, cw, ch);
        }
        let mut lienzo = vec![255u8; cw * ch * 4];
        let Some(inv) = invertir_afin(t) else { return lienzo };
        let dib = bilerp_afin(fuente, inv, cw, ch);
        // drawRect del destino sin antialias: rectángulo del dispositivo redondeado
        let (wsf, hsf) = (ws as f32, hs as f32);
        let esq = [(0.0, 0.0), (wsf, 0.0), (0.0, hsf), (wsf, hsf)].map(|(x, y): (f32, f32)| (t[0] * x + t[1] * y + t[2], t[3] * x + t[4] * y + t[5]));
        let (mut l0, mut t0, mut r0, mut b0) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for (x, y) in esq { l0 = l0.min(x); r0 = r0.max(x); t0 = t0.min(y); b0 = b0.max(y); }
        let r = |v: f32| (v + 0.5).floor() as i64;
        let (il, it) = (r(l0).clamp(0, cw as i64) as usize, r(t0).clamp(0, ch as i64) as usize);
        let (ir, ib) = (r(r0).clamp(0, cw as i64) as usize, r(b0).clamp(0, ch as i64) as usize);
        for y in it..ib { for x in il..ir {
            let i = (y * cw + x) * 4; let a = dib[i + 3] as u32;
            // src-over sobre blanco en lowp: s + div255(255·(255 − a)) = s + 255 − a
            for c in 0..4 { lienzo[i + c] = (dib[i + c] as u32 + 255 - a).min(255) as u8; }
        } }
        lienzo
    }

    /// `srcTile(x, y, w, h, k)` sin limpieza.
    pub fn src_tile(&mut self, x: f64, y: f64, w: f64, h: f64, k: f64) -> Px {
        let cw = ((w * k + 0.5).floor()).max(1.0) as usize;
        let ch = ((h * k + 0.5).floor()).max(1.0) as usize;
        let (cwf, chf) = (cw as f64, ch as f64);
        let d = self.dibujar(cwf / w, chf / h, -x * cwf / w, -y * chf / h, cw, ch);
        Px { w: cw, h: ch, d }
    }

    /// El dibujo de `setup()` al abrir la imagen (lienzo de análisis de hasta 2000 px, o 3200 con «fino»), que deja
    /// su nivel en la caché antes de que la recreación pida nada.
    pub fn setup(&mut self, fino: bool, vectorial: bool) -> Px {
        let cap = if fino { 3200.0 } else { 2000.0 };
        let (w, h) = (self.dw as f64, self.dh as f64);
        let k = (if vectorial { 64.0 } else { 1.0f64 }).min(cap / w.max(h));
        let cw = ((w * k + 0.5).floor()).max(1.0) as usize; let ch = ((h * k + 0.5).floor()).max(1.0) as usize;
        let d = self.dibujar(cw as f64 / w, ch as f64 / h, 0.0, 0.0, cw, ch);
        Px { w: cw, h: ch, d }
    }
}
