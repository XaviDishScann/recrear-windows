//! Conversión de espacio de color como la hace Chrome (Skia m153, pipeline highp con FMA).
//!
//! Chrome corre el pipeline de Skia con instrucciones FMA en cualquier CPU moderna (AVX2), y el Skia
//! precompilado de skia-safe lo corre sin FMA: en unos pocos colores sale ±1. Aquí se reproducen las mismas
//! etapas (SkColorSpaceXformSteps + SkRasterPipeline_opts.h highp) con FMA exacta, para que el resultado sea
//! el de Chrome y el mismo en cualquier PC: con FMA por hardware en la build AVX2 y con una FMA exacta por
//! software en la build genérica.

use skia_safe::ColorSpace;

/// FMA de f32 con redondeo único (a*b + c), igual a la instrucción vfmadd.
#[inline(always)]
pub fn fma(a: f32, b: f32, c: f32) -> f32 {
    #[cfg(target_feature = "fma")]
    { a.mul_add(b, c) }
    #[cfg(not(target_feature = "fma"))]
    {
        // a*b es exacto en f64; la suma se redondea "a impar" para que el paso final a f32 no redondee dos veces.
        let p = a as f64 * b as f64; let c = c as f64;
        let s = p + c;
        if !s.is_finite() { return s as f32; }
        let bb = s - p; let err = (p - (s - bb)) + (c - bb);
        if err != 0.0 && s != 0.0 {
            let bits = s.to_bits();
            if bits & 1 == 0 {
                let hacia_arriba = (err > 0.0) == (s > 0.0);
                return f64::from_bits(if hacia_arriba { bits + 1 } else { bits - 1 }) as f32;
            }
        }
        s as f32
    }
}
#[inline(always)] fn nmad(f: f32, m: f32, a: f32) -> f32 { fma(-f, m, a) }

#[inline(always)]
fn approx_log2(x: f32) -> f32 {
    let bits = x.to_bits();
    let e = bits as f32 * (1.0f32 / (1u32 << 23) as f32);
    let m = f32::from_bits((bits & 0x007f_ffff) | 0x3f00_0000);
    nmad(m, 1.498030302f32, e - 124.225514990f32) - 1.725879990f32 / (0.3520887068f32 + m)
}
#[inline(always)]
fn approx_pow2(x: f32) -> f32 {
    let f = x - x.floor();
    let mut ap = nmad(f, 1.490129070f32, x + 121.274057500f32);
    ap += 27.728023300f32 / (4.84252568f32 - f);
    ap *= (1u32 << 23) as f32;
    // min(max(ap, 0), inf) como _mm256_min_ps/_mm256_max_ps (un NaN da el segundo operando)
    let ap = if ap > 0.0 { ap } else { 0.0 };
    let inf_bits = 0x7f80_0000u32 as f32;
    let ap = if ap < inf_bits { ap } else { inf_bits };
    f32::from_bits(ap.round_ties_even() as i64 as u32)
}
#[inline(always)]
fn approx_powf(x: f32, y: f32) -> f32 { if x == 0.0 || x == 1.0 { x } else { approx_pow2(approx_log2(x) * y) } }

#[derive(Clone, Copy)]
struct Tf { g: f32, a: f32, b: f32, c: f32, d: f32, e: f32, f: f32 }
#[derive(Clone, Copy)]
enum Etapa { Gamma(f32), Parametrica(Tf) }

impl Etapa {
    fn de(tf: Tf) -> Option<Etapa> {
        // skcms_TransferFunction_getType: solo sRGBish (las curvas PQ/HLG van por Skia)
        if tf.g < 0.0 { return None; }
        let s = tf.a + tf.b + tf.c + tf.d + tf.e + tf.f + tf.g;
        if !(s.is_finite() && tf.a >= 0.0 && tf.c >= 0.0 && tf.d >= 0.0 && tf.a * tf.d + tf.b >= 0.0) { return None; }
        Some(if tf.a == 1.0 && tf.b == 0.0 && tf.c == 0.0 && tf.d == 0.0 && tf.e == 0.0 && tf.f == 0.0 { Etapa::Gamma(tf.g) } else { Etapa::Parametrica(tf) })
    }
    #[inline(always)]
    fn aplicar(&self, v: f32) -> f32 {
        let bits = v.to_bits(); let signo = bits & 0x8000_0000; let v = f32::from_bits(bits ^ signo);
        let r = match *self {
            Etapa::Gamma(g) => approx_powf(v, g),
            Etapa::Parametrica(t) => if v <= t.d { fma(t.c, v, t.f) } else { approx_powf(fma(t.a, v, t.b), t.g) + t.e },
        };
        f32::from_bits(r.to_bits() | signo)
    }
}

/// Pasos de SkColorSpaceXformSteps hacia sRGB.
pub struct Pasos { unpremul: bool, lin: Option<Etapa>, mat: Option<[f32; 9]>, cod: Option<Etapa>, premul: bool }

fn sk(cs: &ColorSpace) -> &skia_bindings::SkColorSpace { unsafe { &**(cs as *const ColorSpace as *const *const skia_bindings::SkColorSpace) } }
fn tf_de(t: &skia_bindings::skcms_TransferFunction) -> Tf { Tf { g: t.g, a: t.a, b: t.b, c: t.c, d: t.d, e: t.e, f: t.f } }
fn es_lineal(t: &Tf) -> bool { t.g == 1.0 && t.a == 1.0 && t.b == 0.0 && t.c == 0.0 && t.d == 0.0 && t.e == 0.0 && t.f == 0.0 }

impl Pasos {
    /// None si la conversión necesita etapas que aquí no se reproducen (PQ/HLG); entonces se usa Skia.
    /// `src_premul`/`dst_premul`: tipo de alfa (opaco = el del origen).
    pub fn nuevos(src: &ColorSpace, src_premul: bool, dst_premul: bool, src_opaco: bool) -> Option<Pasos> {
        let dst = ColorSpace::new_srgb();
        let (s, d) = (sk(src), sk(&dst));
        let (src_at, dst_at) = (if src_opaco { 0 } else if src_premul { 1 } else { 2 }, if dst_premul { 1 } else { 2 });
        let dst_at = if src_opaco { src_at } else { dst_at };
        if src.hash() == dst.hash() && src_at == dst_at { return Some(Pasos { unpremul: false, lin: None, mat: None, cod: None, premul: false }); }
        let stf = tf_de(&s.fTransferFn);
        let mut inv: skia_bindings::skcms_TransferFunction = unsafe { std::mem::zeroed() };
        unsafe { skia_bindings::SkColorSpace_invTransferFn(d, &mut inv) };
        let dtf = tf_de(&d.fTransferFn); let dinv = tf_de(&inv);
        let mut linearizar = !es_lineal(&stf);
        let mut codificar = !es_lineal(&dtf);
        let mut unpremul = src_at == 1;
        let gamut = s.fToXYZD50Hash != d.fToXYZD50Hash;
        let mut premul = src_at != 0 && dst_at == 1;
        let mat = if gamut {
            let mut m: skia_bindings::skcms_Matrix3x3 = unsafe { std::mem::zeroed() };
            unsafe { skia_bindings::SkColorSpace_gamutTransformTo(s, d, &mut m) };
            let v = m.vals;
            Some([v[0][0], v[1][0], v[2][0], v[0][1], v[1][1], v[2][1], v[0][2], v[1][2], v[2][2]])
        } else { None };
        if linearizar && !gamut && codificar && s.fTransferFnHash == d.fTransferFnHash { linearizar = false; codificar = false; }
        if unpremul && !linearizar && !codificar && premul { unpremul = false; premul = false; }
        let lin = if linearizar { Some(Etapa::de(stf)?) } else { None };
        let cod = if codificar { Some(Etapa::de(dinv)?) } else { None };
        Some(Pasos { unpremul, lin, mat, cod, premul })
    }

    /// load_8888 → pasos → store_8888, sobre RGBA8 en el sitio.
    pub fn aplicar(&self, px: &mut [u8]) {
        use rayon::prelude::*;
        px.par_chunks_mut(4 * 4096).for_each(|tr| for p in tr.chunks_exact_mut(4) { self.pixel(p) });
    }

    #[inline(always)]
    fn pixel(&self, p: &mut [u8]) {
        let k = 1.0f32 / 255.0;
        let (mut r, mut g, mut b, a) = (p[0] as f32 * k, p[1] as f32 * k, p[2] as f32 * k, p[3] as f32 * k);
        if self.unpremul { let i = 1.0f32 / a; let s = if i < f32::INFINITY { i } else { 0.0 }; r *= s; g *= s; b *= s; }
        if let Some(t) = &self.lin { r = t.aplicar(r); g = t.aplicar(g); b = t.aplicar(b); }
        if let Some(m) = &self.mat {
            let rr = fma(r, m[0], fma(g, m[3], b * m[6]));
            let gg = fma(r, m[1], fma(g, m[4], b * m[7]));
            let bb = fma(r, m[2], fma(g, m[5], b * m[8]));
            r = rr; g = gg; b = bb;
        }
        if let Some(t) = &self.cod { r = t.aplicar(r); g = t.aplicar(g); b = t.aplicar(b); }
        if self.premul { r *= a; g *= a; b *= a; }
        p[0] = a_unorm(r); p[1] = a_unorm(g); p[2] = a_unorm(b); p[3] = a_unorm(a);
    }
}

/// to_unorm(v, 255): round(min(max(0, v*255), 255)) con redondeo al par (cvtps2dq).
#[inline(always)]
fn a_unorm(v: f32) -> u8 {
    let x = v * 255.0;
    if x.is_nan() { return 255; } // _mm256_max_ps(0, NaN) = NaN y _mm256_min_ps(NaN, 255) = 255
    let x = if 0.0 < x { x } else { 0.0 };
    let x = if x < 255.0 { x } else { 255.0 };
    x.round_ties_even() as u8
}

#[cfg(test)]
mod t {
    use super::fma;
    #[test]
    fn fma_exacta() {
        // casos de doble redondeo conocidos y comprobación contra f64 donde no hay ambigüedad
        let mut s = 0x1234_5678u32;
        let mut rnd = || { s ^= s << 13; s ^= s >> 17; s ^= s << 5; f32::from_bits((s & 0x3fff_ffff) | 0x3000_0000) };
        for _ in 0..1_000_000 { let (a, b, c) = (rnd(), rnd(), -rnd()); assert_eq!(fma(a, b, c).to_bits(), a.mul_add(b, c).to_bits()); }
    }
}
