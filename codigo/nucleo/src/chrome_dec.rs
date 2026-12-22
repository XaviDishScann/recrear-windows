//! Abrir una imagen exactamente como Chrome 153 la entrega al lienzo de la app (new Image + drawImage sobre blanco).
//! - JPG: Blink sobre libjpeg-turbo. Para CMYK con ICC se preservan las cuatro tintas hasta la conversión a sRGB.
//! - PNG: como SkPngRustCodec (crate png 0.18.1, mismas transformaciones y reglas de perfil gAMA/cHRM/sRGB/iCCP/cICP);
//!   lo que no llega a decodificarse queda transparente y sale blanco, como en Blink.
//! Devuelve Err con el motivo cuando Chrome no puede abrirla (la app dice «No pude abrir …»).
use skia_safe::{codec, AlphaType, ColorSpace, ColorType, Data, ImageInfo};

#[repr(C)]
struct BjSalida { estado: i32, w: i32, h: i32, rgba: *mut u8, cmyk: i32, icc: *mut u8, icc_len: usize, app1: *mut u8, app1_len: usize, color_space: i32, filas_cmyk: i32 }
unsafe extern "C" { fn bj_decodificar(d: *const u8, len: usize, max_px: usize, o: *mut BjSalida) -> i32; fn bj_decodificar_escala(d: *const u8, len: usize, max_px: usize, num: i32, mcu: *mut i32, o: *mut BjSalida) -> i32; fn bj_liberar(o: *mut BjSalida); }

/// `rgba` es la imagen pintada sobre blanco; `premul`, si la imagen tiene transparencia, los píxeles premultiplicados
/// tal como los guarda Chrome (lo que necesita drawImage a otra escala).
/// `ori`: la orientación EXIF (1..8) que ya se aplicó a `rgba`; Chrome dibuja la imagen sin girar con la matriz girada.
pub struct Decod { pub w: usize, pub h: usize, pub rgba: Vec<u8>, pub completa: bool, pub formato: &'static str, pub premul: Option<Vec<u8>>, pub ori: u16 }

fn con_alfa(px: &[u8]) -> Option<Vec<u8>> { if px.chunks_exact(4).any(|p| p[3] != 255) { Some(px.to_vec()) } else { None } }

/// Tope de Blink: ImageDecoder::SetSize rechaza w*h*4 que no quepa en un entero de 32 bits sin signo... y la app,
/// más arriba, comprueba tamaños. Se deja amplio; la memoria la vigila quien llama.
const MAX_PX: usize = (u32::MAX as usize) / 4;

fn sniff(b: &[u8]) -> Option<&'static str> {
    if b.len() >= 3 && b[0] == 0xFF && b[1] == 0xD8 && b[2] == 0xFF { return Some("jpeg"); }
    if b.len() >= 8 && &b[..8] == b"\x89PNG\r\n\x1a\n" { return Some("png"); }
    None
}

/// Orientación EXIF (1..8) del APP1 «Exif\0\0», como SkExif: TIFF II/MM, IFD0, etiqueta 0x0112 SHORT.
fn orientacion(app1: &[u8]) -> u16 {
    if app1.len() < 6 + 8 { return 1; }
    let t = &app1[6..];
    let le = match &t[..2] { b"II" => true, b"MM" => false, _ => return 1 };
    let u16_ = |o: usize| -> Option<u16> { t.get(o..o + 2).map(|s| if le { u16::from_le_bytes([s[0], s[1]]) } else { u16::from_be_bytes([s[0], s[1]]) }) };
    let u32_ = |o: usize| -> Option<u32> { t.get(o..o + 4).map(|s| if le { u32::from_le_bytes([s[0], s[1], s[2], s[3]]) } else { u32::from_be_bytes([s[0], s[1], s[2], s[3]]) }) };
    if u16_(2) != Some(42) { return 1; }
    let Some(ifd) = u32_(4) else { return 1 }; let ifd = ifd as usize;
    let Some(n) = u16_(ifd) else { return 1 };
    for i in 0..n as usize {
        let e = ifd + 2 + 12 * i;
        let (Some(tag), Some(ty), Some(cnt)) = (u16_(e), u16_(e + 2), u32_(e + 4)) else { return 1 };
        if tag == 0x0112 {
            if ty != 3 || cnt != 1 { return 1; }
            let v = u16_(e + 8).unwrap_or(1);
            return if (1..=8).contains(&v) { v } else { 1 };
        }
    }
    1
}

/// Aplica la orientación EXIF (las 8 de TIFF) a un búfer RGBA.
fn orientar(w: usize, h: usize, px: Vec<u8>, o: u16) -> (usize, usize, Vec<u8>) {
    if o <= 1 || o > 8 { return (w, h, px); }
    let swap = o >= 5; let (nw, nh) = if swap { (h, w) } else { (w, h) };
    let mut out = vec![0u8; px.len()];
    for y in 0..nh { for x in 0..nw {
        // (x, y) en la salida → (sx, sy) en la fuente
        let (sx, sy) = match o {
            2 => (w - 1 - x, y), 3 => (w - 1 - x, h - 1 - y), 4 => (x, h - 1 - y),
            5 => (y, x), 6 => (y, h - 1 - x), 7 => (w - 1 - y, h - 1 - x), 8 => (w - 1 - y, x), _ => (x, y) };
        let (s, d) = ((sy * w + sx) * 4, (y * nw + x) * 4); out[d..d + 4].copy_from_slice(&px[s..s + 4]);
    } }
    (nw, nh, out)
}

/// Une los trozos APP2 ICC_PROFILE como SkJpegMetadataDecoder (número de trozo 1..n, mismo n, sin huecos ni repetidos).
fn icc_jpeg(raw: &[u8]) -> Option<Vec<u8>> {
    let mut trozos: Vec<(u8, u8, &[u8])> = vec![]; let mut i = 0;
    while i + 4 <= raw.len() { let l = u32::from_ne_bytes(raw[i..i + 4].try_into().unwrap()) as usize; let d = &raw[i + 4..i + 4 + l]; trozos.push((d[12], d[13], &d[14..])); i += 4 + l; }
    if trozos.is_empty() { return None; }
    let n = trozos[0].1; if n == 0 { return None; }
    let mut partes: Vec<Option<&[u8]>> = vec![None; n as usize];
    for (seq, cnt, d) in trozos { if cnt != n || seq == 0 || seq > n || partes[seq as usize - 1].is_some() { return None; } partes[seq as usize - 1] = Some(d); }
    let mut o = vec![]; for p in partes { o.extend_from_slice(p?); } Some(o)
}

/// Convierte de un espacio de color a sRGB como al pintar la imagen etiquetada en el lienzo (tubería de Skia).
fn a_srgb(w: usize, h: usize, px: &mut [u8], cs: &ColorSpace) {
    if let Some(p) = crate::color_fma::Pasos::nuevos(cs, true, true, false) { p.aplicar(px); return; }
    let src = ImageInfo::new((w as i32, h as i32), ColorType::RGBA8888, AlphaType::Premul, cs.clone());
    let dst = ImageInfo::new((w as i32, h as i32), ColorType::RGBA8888, AlphaType::Premul, ColorSpace::new_srgb());
    let rb = w * 4; let mut copia = px.to_vec();
    if let Some(pm) = skia_safe::Pixmap::new(&src, &mut copia, rb) { let _ = pm.read_pixels(&dst, px, rb, (0, 0)); }
}


use skia_bindings::{skcms_ICCProfile, skcms_PixelFormat, skcms_AlphaFormat};
unsafe extern "C" {
    fn skcms_ParseWithA2BPriority(buf: *const u8, len: usize, prio: *const i32, n: i32, out: *mut skcms_ICCProfile) -> bool;
    fn skcms_Transform(src: *const u8, sf: skcms_PixelFormat, sa: skcms_AlphaFormat, sp: *const skcms_ICCProfile,
                       dst: *mut u8, df: skcms_PixelFormat, da: skcms_AlphaFormat, dp: *const skcms_ICCProfile, n: usize) -> bool;
}
/// skcms_Parse (en línea en la cabecera): prioridad A2B0, A2B1.
fn skcms_leer(icc: &[u8]) -> Option<Box<skcms_ICCProfile>> {
    let mut p: Box<skcms_ICCProfile> = Box::new(unsafe { std::mem::zeroed() });
    let prio = [0i32, 1];
    if unsafe { skcms_ParseWithA2BPriority(icc.as_ptr(), icc.len(), prio.as_ptr(), 2, &mut *p) } { Some(p) } else { None }
}
fn perfil_de(cs: &ColorSpace) -> Box<skcms_ICCProfile> {
    let mut p: Box<skcms_ICCProfile> = Box::new(unsafe { std::mem::zeroed() });
    use skia_safe::wrapper::PointerWrapper;
    unsafe { skia_bindings::SkColorSpace_toProfile(cs.inner(), &mut *p) };
    p
}
/// skcms_Transform de RGBA8 in situ. alfas: 0 opaco, 1 sin premultiplicar, 2 premultiplicado.
fn skcms_rgba(px: &mut [u8], src: &skcms_ICCProfile, dst: &skcms_ICCProfile, a_s: u8, a_d: u8) -> bool {
    let af = |a: u8| match a { 0 => skcms_AlphaFormat::skcms_AlphaFormat_Opaque, 1 => skcms_AlphaFormat::skcms_AlphaFormat_Unpremul, _ => skcms_AlphaFormat::skcms_AlphaFormat_PremulAsEncoded };
    let f = skcms_PixelFormat::skcms_PixelFormat_RGBA_8888; let p = px.as_mut_ptr();
    unsafe { skcms_Transform(p, f, af(a_s), src, p, f, af(a_d), dst, px.len() / 4) }
}
const SIG_RGB: u32 = 0x5247_4220; const SIG_CMYK: u32 = 0x434D_594B; const SIG_GRAY: u32 = 0x4752_4159;

/// Perfil ICC como skia::ColorProfile de Chromium: exacto si SkColorSpace lo representa; si no, se convierte al
/// decodificar hacia una etiqueta aproximada (curva sRGB con la gama del perfil, o sRGB) y esa etiqueta se pinta.
enum PerfilBlink { Exacto(ColorSpace), Aprox { icc: Vec<u8>, etiqueta: ColorSpace } }

fn perfil_blink(icc: &[u8]) -> Option<(u32, PerfilBlink)> {
    let p = skcms_leer(icc)?;
    let dcs = p.data_color_space;
    if let Some(cs) = ColorSpace::new_icc(icc) { return Some((dcs, PerfilBlink::Exacto(cs))); }
    if p.has_toXYZD50 {
        let m = p.toXYZD50.vals;
        let m = skia_safe::ColorSpaceXYZ { vals: m };
        if let Some(cs) = ColorSpace::new_rgb(&skia_safe::named_transfer_fn::SRGB, &m) { return Some((dcs, PerfilBlink::Aprox { icc: icc.to_vec(), etiqueta: cs })); }
    }
    Some((dcs, PerfilBlink::Aprox { icc: icc.to_vec(), etiqueta: ColorSpace::new_srgb() }))
}

/// Aplica un perfil a RGBA8 opaco: transformación al decodificar (si no es exacto) y conversión a sRGB al pintar.
fn aplicar_perfil_opaco(w: usize, h: usize, px: &mut [u8], p: &PerfilBlink) {
    match p {
        PerfilBlink::Exacto(cs) => { if !cs.is_srgb() { a_srgb(w, h, px, cs); } }
        PerfilBlink::Aprox { icc, etiqueta } => {
            if let Some(src) = skcms_leer(icc) { skcms_rgba(px, &src, &perfil_de(etiqueta), 0, 0); }
            if !etiqueta.is_srgb() { a_srgb(w, h, px, etiqueta); }
        }
    }
}

fn sobre_blanco_premul(px: &mut [u8]) { for p in px.chunks_exact_mut(4) { let a = p[3] as u32; for k in 0..3 { p[k] = (p[k] as u32 + 255 - a) as u8; } p[3] = 255; } }

fn jpeg(b: &[u8]) -> Result<Decod, String> { jpeg_num(b, 8, &mut [0; 4]) }

/// Tamaños a los que Blink deja decodificar este JPG a escala (JPEGImageReader: numeradores 1..8 sobre 8,
/// salvo que la imagen no tenga un número entero de MCU, crbug 890745). Vacío = solo tamaño original.
/// Los tamaños son los de la imagen tal como está guardada (sin aplicar el giro EXIF).
pub fn jpeg_tamanos(b: &[u8]) -> Vec<(usize, usize)> {
    let mut mcu = [0i32; 4];
    let mut o: BjSalida = unsafe { std::mem::zeroed() };
    let e = unsafe { bj_decodificar_escala(b.as_ptr(), b.len(), MAX_PX, 1, mcu.as_mut_ptr(), &mut o) };
    let (w, h) = (mcu[2] as usize, mcu[3] as usize);
    unsafe { bj_liberar(&mut o) };
    if e == 0 || mcu[0] <= 0 || mcu[1] <= 0 { return vec![]; }
    if w % mcu[0] as usize != 0 || h % mcu[1] as usize != 0 { return vec![]; }
    // jpeg_calc_output_dimensions: ceil(dim * num / 8)
    (1..=8).map(|n| ((w * n + 7) / 8, (h * n + 7) / 8)).collect()
}

/// Decodificación a escala num/8 como la de Blink (mismo color; premultiplicada y sin componer sobre blanco).
pub fn jpeg_escala(b: &[u8], num: i32) -> Option<(usize, usize, Vec<u8>)> {
    let d = jpeg_num(b, num, &mut [0; 4]).ok()?;
    let px = d.premul.unwrap_or(d.rgba);
    Some((d.w, d.h, px))
}

// skcms espera las cuatro tintas invertidas de libjpeg. Usar colorimetría
// relativa cuando el perfil tenga A2B1, y el intento perceptual en su defecto.
fn cmyk_a_srgb(px: &mut [u8], icc: Option<&[u8]>) {
    if let Some(icc) = icc {
        let mut perfil: Box<skcms_ICCProfile> = Box::new(unsafe { std::mem::zeroed() });
        let prio = [1i32, 0];
        let valido = unsafe {
            skcms_ParseWithA2BPriority(icc.as_ptr(), icc.len(), prio.as_ptr(), 2, &mut *perfil)
        };
        if valido && perfil.data_color_space == SIG_CMYK
            && skcms_rgba(px, &perfil, &perfil_de(&ColorSpace::new_srgb()), 1, 0) {
            return;
        }
    }
    for tinta in px.chunks_exact_mut(4) {
        let negro = u16::from(tinta[3]);
        for v in &mut tinta[..3] { *v = (u16::from(*v) * negro / 255) as u8; }
        tinta[3] = 255;
    }
}

fn jpeg_num(b: &[u8], num: i32, mcu: &mut [i32; 4]) -> Result<Decod, String> {
    let mut o: BjSalida = unsafe { std::mem::zeroed() };
    let e = unsafe { bj_decodificar_escala(b.as_ptr(), b.len(), MAX_PX, num, mcu.as_mut_ptr(), &mut o) };
    if e == 0 { unsafe { bj_liberar(&mut o) }; return Err("el JPG está dañado y no se puede leer su cabecera".into()); }
    let (w, h) = (o.w as usize, o.h as usize);
    let mut px = unsafe { std::slice::from_raw_parts(o.rgba, w * h * 4) }.to_vec();
    let icc = if o.icc.is_null() { None } else { icc_jpeg(unsafe { std::slice::from_raw_parts(o.icc, o.icc_len) }) };
    let ori = if o.app1.is_null() { 1 } else { orientacion(unsafe { std::slice::from_raw_parts(o.app1, o.app1_len) }) };
    let filas = (o.filas_cmyk as usize).min(h);
    let jcs = o.color_space;
    unsafe { bj_liberar(&mut o) };
    if filas > 0 {
        cmyk_a_srgb(&mut px[..filas * w * 4], icc.as_deref());
    } else if let Some(icc) = icc { if let Some((dcs, p)) = perfil_blink(&icc) {
        let vale = match jcs { 4 | 5 => false, 1 => dcs == SIG_GRAY || dcs == SIG_RGB, _ => dcs == SIG_RGB };
        if vale { aplicar_perfil_opaco(w, h, &mut px, &p); }
    } }
    let (w, h, mut px) = orientar(w, h, px, ori);
    let premul = con_alfa(&px);
    sobre_blanco_premul(&mut px);
    Ok(Decod { w, h, rgba: px, completa: e == 1, formato: "jpeg", premul, ori })
}

fn png(b: &[u8]) -> Result<Decod, String> {
    let Some(mut c) = codec::Codec::from_data_with_decoders(Data::new_copy(b), &[codec::png_decoder::decoder()]) else { return Err("el PNG está dañado y no se puede leer su cabecera".into()) };
    let d = c.dimensions(); let (w, h) = (d.width as usize, d.height as usize);
    let info = ImageInfo::new(d, ColorType::RGBA8888, AlphaType::Premul, ColorSpace::new_srgb());
    let rb = w * 4; let mut px = vec![0u8; w * h * 4];
    let mut opt = codec::Options::default(); opt.zero_initialized = codec::ZeroInitialized::Yes;
    let r = c.start_incremental_decode(&info, &mut px, rb, &opt);
    let completa = if r == codec::Result::Success { c.incremental_decode().0 == codec::Result::Success } else { false };
    let ori = skia_origen(c.origin());
    let (w, h, mut px) = orientar(w, h, px, ori);
    let premul = con_alfa(&px);
    sobre_blanco_premul(&mut px);
    Ok(Decod { w, h, rgba: px, completa, formato: "png", premul, ori })
}


unsafe extern "C" { fn skcms_PrimariesToXYZD50(rx: f32, ry: f32, gx: f32, gy: f32, bx: f32, by: f32, wx: f32, wy: f32, out: *mut [[f32; 3]; 3]) -> bool; }

/// Perfil de color de un PNG como CreateColorProfile de SkPngRustCodec (Skia de Chrome 153).
/// Some(Ok(cs)) = espacio exacto (Blink lo etiqueta y convierte al pintar); Some(Err(())) = ICC no exacto;
/// None = sin perfil (se toma como sRGB).
fn perfil_png(info: &png::Info, es_gris: bool) -> Option<Result<ColorSpace, ()>> {
    if let Some(c) = info.coding_independent_code_points.as_ref() {
        if c.matrix_coefficients == 0 && c.is_video_full_range_image {
            // Los dos valores vienen del archivo: se convierten sin `transmute` (un valor que no es variante del enum sería
            // comportamiento indefinido aunque luego no se usara). Mismos casos válidos que SkNamedPrimaries/TransferFn.
            if let (Some(p), Some(t)) = (cicp_primarias(c.color_primaries), cicp_transferencia(c.transfer_function)) {
                if let Some(cs) = ColorSpace::new_cicp(p, t) { return Some(Ok(cs)); }
            }
        }
    }
    if let Some(icc) = info.icc_profile.as_ref() {
        let icc: &[u8] = icc.as_ref();
        if let Some(r) = icc_valido(icc) {
            // isCompatibleColorProfileAndType: CMYK nunca; perfil gris solo con imagen gris.
            let ds = if icc.len() >= 20 { &icc[16..20] } else { b"    " };
            if ds == b"CMYK" || (ds == b"GRAY" && !es_gris) { return None; }
            return Some(r);
        }
    }
    if info.srgb.is_some() { return None; }
    let gamma = match info.gama_chunk { Some(g) => 0.00001_f32 * (g.into_scaled() as f32), None => return None };
    if gamma <= 0.0 { return None; }
    let m = match info.chrm_chunk.as_ref() {
        None => {
            let tmp = gamma * 2.2_f32;
            if 0.95_f32 < tmp && tmp < 1.05_f32 { return None; }
            skia_safe::named_gamut::SRGB.vals
        }
        Some(c) => {
            let f = |v: png::ScaledFloat| 0.00001_f32 * (v.into_scaled() as f32);
            let mut m = [[0f32; 3]; 3];
            if !unsafe { skcms_PrimariesToXYZD50(f(c.red.0), f(c.red.1), f(c.green.0), f(c.green.1), f(c.blue.0), f(c.blue.1), f(c.white.0), f(c.white.1), &mut m) } { return None; }
            m
        }
    };
    let tf = skia_safe::ColorSpaceTransferFn { g: 1.0 / gamma, a: 1.0, b: 0.0, c: 0.0, d: 0.0, e: 0.0, f: 0.0 };
    // Como un perfil analítico (SkCodecs::ColorProfile::Make(fn, xyz)): siempre exacto si skia lo acepta.
    match ColorSpace::new_rgb(&tf, &skia_safe::ColorSpaceXYZ { vals: m }) { Some(cs) => Some(Ok(cs)), None => Some(Err(())) }
}

/// Primarias cICP que Skia conoce (SkNamedPrimaries::CicpId); None para cualquier otro valor del archivo.
fn cicp_primarias(v: u8) -> Option<skia_safe::named_primaries::CicpId> {
    use skia_safe::named_primaries::CicpId as P;
    Some(match v {
        1 => P::Rec709, 4 => P::Rec470SystemM, 5 => P::Rec470SystemBG, 6 => P::Rec601, 7 => P::SMPTE_ST_240, 8 => P::GenericFilm,
        9 => P::Rec2020, 10 => P::SMPTE_ST_428_1, 11 => P::SMPTE_RP_431_2, 12 => P::SMPTE_EG_432_1, 22 => P::ITU_T_H273_Value22,
        _ => return None,
    })
}

/// Funciones de transferencia cICP que Skia conoce (SkNamedTransferFn::CicpId); None para cualquier otro valor del archivo.
fn cicp_transferencia(v: u8) -> Option<skia_safe::named_transfer_fn::CicpId> {
    use skia_safe::named_transfer_fn::CicpId as T;
    Some(match v {
        1 => T::Rec709, 4 => T::Rec470SystemM, 5 => T::Rec470SystemBG, 6 => T::Rec601, 7 => T::SMPTE_ST_240, 8 => T::Linear,
        11 => T::IEC61966_2_4, 13 => T::IEC61966_2_1, 14 => T::Rec2020_10bit, 15 => T::Rec2020_12bit, 16 => T::PQ,
        17 => T::SMPTE_ST_428_1, 18 => T::HLG,
        _ => return None,
    })
}

/// Pasadas Adam7 en el orden del crate png (se saltan las vacías): ancho de cada fila.
fn anchos_adam7(w: usize, h: usize) -> Vec<usize> {
    let c = [(8, 0, 8, 0), (8, 4, 8, 0), (4, 0, 8, 4), (4, 2, 4, 0), (2, 0, 4, 2), (2, 1, 2, 0), (1, 0, 2, 1)];
    let mut v = vec![];
    for (xs, xo, ys, yo) in c { let n = if w > xo { (w - xo + xs - 1) / xs } else { 0 }; let l = if h > yo { (h - yo + ys - 1) / ys } else { 0 }; if n == 0 || l == 0 { continue; } for _ in 0..l { v.push(n); } }
    v
}

/// ¿skcms entiende el ICC? Ok(cs) si SkColorSpace lo representa exacto, Err(()) si sólo aproximado.
fn icc_valido(icc: &[u8]) -> Option<Result<ColorSpace, ()>> {
    // misma lectura que skcms_Parse, en un skcms_ICCProfile bien alineado (antes: un Vec<u8> y otra firma de la función)
    skcms_leer(icc)?;
    Some(ColorSpace::new_icc(icc).ok_or(()))
}

/// PNG como SkPngRustCodec de Chrome 153: crate `png` 0.18.1 con las mismas transformaciones (EXPAND para RGB y gris,
/// STRIP_16 sólo en gris de 16 bits), paleta con tRNS premultiplicada, 16 bits por su byte alto (SkSwizzler),
/// perfil etiquetado y convertido a sRGB al pintar. Lo que no llega a decodificarse queda transparente (blanco).
fn png_chrome(b: &[u8]) -> Result<Decod, String> {
    let mut op = png::DecodeOptions::default(); op.set_ignore_text_chunk(true);
    let mut dec = png::Decoder::new_with_options(std::io::Cursor::new(b), op);
    let cabecera = || "el PNG está dañado y no se puede leer su cabecera".to_string();
    let hi = dec.read_header_info().map_err(|_| cabecera())?;
    let mut t = match hi.color_type {
        png::ColorType::Rgb | png::ColorType::Grayscale => png::Transformations::EXPAND,
        png::ColorType::Rgba | png::ColorType::GrayscaleAlpha if (hi.bit_depth as u8) < 8 => png::Transformations::EXPAND,
        _ => png::Transformations::IDENTITY,
    };
    if hi.bit_depth == png::BitDepth::Sixteen && matches!(hi.color_type, png::ColorType::Grayscale | png::ColorType::GrayscaleAlpha) { t |= png::Transformations::STRIP_16; }
    dec.set_transformations(t);
    let mut rd = dec.read_info().map_err(|_| cabecera())?;
    let (ct, bd) = rd.output_color_type();
    let info = rd.info();
    let (w, h) = (info.width as usize, info.height as usize);
    if w == 0 || h == 0 || w > 1_000_000 || h > 1_000_000 || w.saturating_mul(h) > MAX_PX { return Err("la imagen PNG es demasiado grande o no tiene tamaño".into()); }
    let es_gris = matches!(ct, png::ColorType::Grayscale | png::ColorType::GrayscaleAlpha);
    let perfil = perfil_png(info, es_gris);
    if matches!(perfil, Some(Err(()))) { return png(b); } // ICC sólo aproximado: lo transforma el códec al decodificar.
    // Tabla de colores (createColorTable): premultiplicada, rellenada con el último color hasta 2^bits.
    let mut tabla: Vec<[u8; 4]> = vec![];
    if ct == png::ColorType::Indexed {
        let Some(pl) = info.palette.as_ref() else { return Err(cabecera()) };
        let n = (pl.len() / 3).min(256); let tr: &[u8] = info.trns.as_deref().unwrap_or(&[]);
        for i in 0..n { let (r, g, bl) = (pl[3 * i], pl[3 * i + 1], pl[3 * i + 2]);
            if i < tr.len() { let a = tr[i]; tabla.push([mul255(r, a), mul255(g, a), mul255(bl, a), a]); } else { tabla.push([r, g, bl, 255]); } }
        let max = 1usize << (bd as u8); let ult = tabla.last().copied().unwrap_or([0, 0, 0, 255]);
        while tabla.len() < max { tabla.push(ult); }
    }
    let orient = info.exif_metadata.as_ref().map(|e| { let mut v = b"Exif\0\0".to_vec(); v.extend_from_slice(e); orientacion(&v) }).unwrap_or(1);
    let entrelazado = info.interlaced;
    let bits = bd as u8 as usize; let muestras = ct.samples();
    // Con transparencia y perfil distinto de sRGB, Chrome convierte el color desde los valores sin premultiplicar
    // (16 bits: sólo el byte alto, como el SkSwizzler) y premultiplica después; se guarda aquí el RGBA sin premultiplicar.
    let tiene_alfa = matches!(ct, png::ColorType::Rgba | png::ColorType::GrayscaleAlpha) || (ct == png::ColorType::Indexed && info.trns.is_some());
    let cs_conv = match perfil.as_ref() { Some(Ok(cs)) if !es_srgb(cs) && tiene_alfa => Some(cs.clone()), _ => None };
    let mut crudo: Vec<u16> = if cs_conv.is_some() { vec![0u16; w * h * 4] } else { vec![] };
    let mut tabla_u = tabla.clone();
    if cs_conv.is_some() && ct == png::ColorType::Indexed {
        let pl = info.palette.as_ref().unwrap(); let tr: &[u8] = info.trns.as_deref().unwrap_or(&[]);
        for (i, e) in tabla_u.iter_mut().enumerate() { if i < pl.len() / 3 { *e = [pl[3 * i], pl[3 * i + 1], pl[3 * i + 2], if i < tr.len() { tr[i] } else { 255 }]; } }
        let n = (pl.len() / 3).min(256); if n > 0 { let u = tabla_u[n - 1]; for e in tabla_u.iter_mut().skip(n) { *e = u; } }
    }
    let crudo_fila = |src: &[u8], dst: &mut [u16], ancho: usize| {
        for x in 0..ancho {
            let v: [u16; 4] = match (ct, bits) {
                (png::ColorType::Indexed, _) => { let idx = (src[x * bits / 8] >> (8 - bits - (x * bits) % 8)) & ((1u16 << bits) - 1) as u8; let t = tabla_u[idx as usize]; [t[0] as u16, t[1] as u16, t[2] as u16, t[3] as u16] }
                (png::ColorType::GrayscaleAlpha, _) => { let (g, a) = (src[2 * x] as u16, src[2 * x + 1] as u16); [g, g, g, a] }
                (png::ColorType::Rgba, 8) => [src[4 * x] as u16, src[4 * x + 1] as u16, src[4 * x + 2] as u16, src[4 * x + 3] as u16],
                (png::ColorType::Rgba, _) => { let q = |k: usize| src[8 * x + 2 * k] as u16; [q(0), q(1), q(2), q(3)] }
                _ => [0, 0, 0, 0],
            };
            dst[4 * x..4 * x + 4].copy_from_slice(&v);
        }
    };
    let mut px = vec![0u8; w * h * 4];
    let conv = |src: &[u8], dst: &mut [u8], ancho: usize| {
        for x in 0..ancho {
            let o = &mut dst[4 * x..4 * x + 4];
            let v: [u8; 4] = match (ct, bits) {
                (png::ColorType::Indexed, _) => { let idx = (src[x * bits / 8] >> (8 - bits - (x * bits) % 8)) & ((1u16 << bits) - 1) as u8; tabla[idx as usize] }
                (png::ColorType::Grayscale, _) => { let g = src[x]; [g, g, g, 255] }
                (png::ColorType::GrayscaleAlpha, _) => { let (g, a) = (src[2 * x], src[2 * x + 1]); let gp = mul255(g, a); [gp, gp, gp, a] }
                (png::ColorType::Rgb, 8) => [src[3 * x], src[3 * x + 1], src[3 * x + 2], 255],
                (png::ColorType::Rgb, _) => [src[6 * x], src[6 * x + 2], src[6 * x + 4], 255],
                (png::ColorType::Rgba, 8) => { let a = src[4 * x + 3]; [mul255(src[4 * x], a), mul255(src[4 * x + 1], a), mul255(src[4 * x + 2], a), a] }
                (png::ColorType::Rgba, _) => { let a = src[8 * x + 6]; [mul255(src[8 * x], a), mul255(src[8 * x + 2], a), mul255(src[8 * x + 4], a), a] }
            };
            o.copy_from_slice(&v);
        }
    };
    let _ = muestras;
    let mut completa = true;
    if !entrelazado {
        let mut y = 0;
        loop {
            match rd.next_row() {
                Ok(Some(row)) => { if y < h { conv(row.data(), &mut px[y * w * 4..(y + 1) * w * 4], w); if cs_conv.is_some() { crudo_fila(row.data(), &mut crudo[y * w * 4..(y + 1) * w * 4], w); } } y += 1; }
                Ok(None) => break,
                Err(_) => { completa = false; break; }
            }
        }
        if y < h { completa = false; }
    } else {
        // Cada fila de una pasada Adam7 se convierte a RGBA premultiplicado y se "extiende" (splat) como Skia.
        let mut fila = vec![0u8; w * 4];
        let mut vistas = 0usize; let anchos = anchos_adam7(w, h);
        loop {
            match rd.next_interlaced_row() {
                Ok(Some(row)) => {
                    let png::InterlaceInfo::Adam7(ai) = *row.interlace() else { break };
                    let n = anchos.get(vistas).copied().unwrap_or(0);
                    fila.iter_mut().for_each(|v| *v = 0);
                    conv(row.data(), &mut fila, n);
                    png::splat_interlaced_row(&mut px, w * 4, &fila[..n * 4], &ai, 32);
                    if cs_conv.is_some() {
                        let mut fu = vec![0u16; w * 4]; crudo_fila(row.data(), &mut fu, n);
                        let fb: Vec<u8> = fu[..n * 4].iter().flat_map(|v| v.to_ne_bytes()).collect();
                        let mut cb: Vec<u8> = crudo.iter().flat_map(|v| v.to_ne_bytes()).collect();
                        png::splat_interlaced_row(&mut cb, w * 8, &fb, &ai, 64);
                        for (k, c) in cb.chunks_exact(2).enumerate() { crudo[k] = u16::from_ne_bytes([c[0], c[1]]); }
                    }
                    vistas += 1;
                }
                Ok(None) => break,
                Err(_) => { completa = false; break; }
            }
        }
        if vistas == 0 { completa = false; }
    }
    let _ = completa;
    if let Some(cs) = cs_conv.as_ref() { desde_sin_premul(w, h, &crudo, cs, &mut px); }
    let (w, h, mut px) = orientar(w, h, px, orient);
    let premul = con_alfa(&px);
    if cs_conv.is_some() { sobre_blanco_premul(&mut px); } else { match perfil.as_ref() { Some(Ok(cs)) if !es_srgb(cs) => pintar_sobre_blanco(w, h, &mut px, cs), _ => sobre_blanco_premul(&mut px) } }
    Ok(Decod { w, h, rgba: px, completa, formato: "png", premul, ori: orient })
}

fn mul255(c: u8, a: u8) -> u8 { let p = c as u32 * a as u32 + 128; ((p + (p >> 8)) >> 8) as u8 }
/// Pinta la imagen etiquetada sobre un lienzo sRGB blanco, como drawImage en el canvas de la app.
fn pintar_sobre_blanco(w: usize, h: usize, px: &mut [u8], cs: &ColorSpace) {
    let src = ImageInfo::new((w as i32, h as i32), ColorType::RGBA8888, AlphaType::Premul, cs.clone());
    let Some(img) = skia_safe::images::raster_from_data(&src, Data::new_copy(px), w * 4) else { return };
    let dst = ImageInfo::new((w as i32, h as i32), ColorType::RGBA8888, AlphaType::Premul, ColorSpace::new_srgb());
    let Some(mut sup) = skia_safe::surfaces::raster(&dst, w * 4, None) else { return };
    sup.canvas().clear(skia_safe::Color::WHITE);
    sup.canvas().draw_image(&img, (0, 0), None);
    let _ = sup.canvas().read_pixels(&dst, px, w * 4, (0, 0));
}
/// RGBA8 sin premultiplicar en el espacio `cs` → RGBA8 premultiplicado sRGB (gestión de color de Skia).
fn desde_sin_premul(w: usize, h: usize, crudo: &[u16], cs: &ColorSpace, px: &mut [u8]) {
    let dst = ImageInfo::new((w as i32, h as i32), ColorType::RGBA8888, AlphaType::Premul, ColorSpace::new_srgb());
    let mut b: Vec<u8> = crudo.iter().map(|&v| v as u8).collect();
    if let Some(p) = crate::color_fma::Pasos::nuevos(cs, false, true, false) { p.aplicar(&mut b); px.copy_from_slice(&b); return; }
    let src = ImageInfo::new((w as i32, h as i32), ColorType::RGBA8888, AlphaType::Unpremul, cs.clone());
    if let Some(pm) = skia_safe::Pixmap::new(&src, &mut b, w * 4) { let _ = pm.read_pixels(&dst, px, w * 4, (0, 0)); }
}
fn es_srgb(cs: &ColorSpace) -> bool { cs.is_srgb() }

fn skia_origen(o: codec::EncodedOrigin) -> u16 {
    use codec::EncodedOrigin::*;
    match o { TopLeft => 1, TopRight => 2, BottomRight => 3, BottomLeft => 4, LeftTop => 5, RightTop => 6, RightBottom => 7, LeftBottom => 8 }
}

pub fn abrir(b: &[u8]) -> Result<Decod, String> {
    match sniff(b) {
        Some("jpeg") => jpeg(b),
        Some("png") => png_chrome(b),
        _ => Err("no reconozco el formato de este archivo".into()),
    }
}

/// Solo para sondas: aplica un perfil ICC a RGBA8 opaco. modo 0 = skcms_Transform a sRGB; 1 = SkColorSpace (lectura con conversión).
pub fn sonda_xform(icc: &[u8], w: usize, h: usize, px: &mut [u8], modo: u8) {
    if modo == 0 { if let Some(s) = skcms_leer(icc) { skcms_rgba(px, &s, &perfil_de(&ColorSpace::new_srgb()), 0, 0); } }
    else if let Some(cs) = ColorSpace::new_icc(icc) { a_srgb(w, h, px, &cs); }
}
