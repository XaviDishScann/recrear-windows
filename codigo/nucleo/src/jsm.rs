//! Matemáticas con los mismos resultados que V8 (Chromium 156): redondeo correcto (CORE-MATH),
//! Math.hypot con el algoritmo de V8 y Math.round / Number.toString / toFixed de JavaScript.

// CORE-MATH en C, compilado dos veces (build.rs). Se elige una vez, según la CPU:
// AVX2+FMA si la hay, y si no la versión para cualquier x86-64. Los bits son los mismos.
mod cm {
    type F1 = unsafe extern "C" fn(f64) -> f64;
    type F2 = unsafe extern "C" fn(f64, f64) -> f64;
    unsafe extern "C" {
        fn cr_cbrt_base(x: f64) -> f64; fn cr_exp_base(x: f64) -> f64; fn cr_sin_base(x: f64) -> f64;
        fn cr_cos_base(x: f64) -> f64; fn cr_acos_base(x: f64) -> f64; fn cr_atan2_base(y: f64, x: f64) -> f64;
    }
    #[cfg(target_arch = "x86_64")]
    unsafe extern "C" {
        fn cr_cbrt_v3(x: f64) -> f64; fn cr_exp_v3(x: f64) -> f64; fn cr_sin_v3(x: f64) -> f64;
        fn cr_cos_v3(x: f64) -> f64; fn cr_acos_v3(x: f64) -> f64; fn cr_atan2_v3(y: f64, x: f64) -> f64;
    }
    pub struct T { pub cbrt: F1, pub exp: F1, pub sin: F1, pub cos: F1, pub acos: F1, pub atan2: F2, pub avanzada: bool }
    fn elegir() -> T {
        #[cfg(target_arch = "x86_64")]
        if std::env::var_os("RECREAR_CPU_BASICA").is_none()
            && std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma") {
            return T { cbrt: cr_cbrt_v3, exp: cr_exp_v3, sin: cr_sin_v3, cos: cr_cos_v3, acos: cr_acos_v3, atan2: cr_atan2_v3, avanzada: true };
        }
        T { cbrt: cr_cbrt_base, exp: cr_exp_base, sin: cr_sin_base, cos: cr_cos_base, acos: cr_acos_base, atan2: cr_atan2_base, avanzada: false }
    }
    pub static F: std::sync::LazyLock<T> = std::sync::LazyLock::new(elegir);
}
/// true si las funciones matemáticas usan la versión con AVX2+FMA de esta CPU.
pub fn cpu_avanzada() -> bool { cm::F.avanzada }
#[inline] pub fn cbrt(x: f64) -> f64 { unsafe { (cm::F.cbrt)(x) } }
#[inline] pub fn exp(x: f64) -> f64 { unsafe { (cm::F.exp)(x) } }
#[inline] pub fn sin(x: f64) -> f64 { unsafe { (cm::F.sin)(x) } }
#[inline] pub fn cos(x: f64) -> f64 { unsafe { (cm::F.cos)(x) } }
#[inline] pub fn acos(x: f64) -> f64 { unsafe { (cm::F.acos)(x) } }
#[inline] pub fn atan2(y: f64, x: f64) -> f64 { unsafe { (cm::F.atan2)(y, x) } }
#[inline] pub fn sqrt(x: f64) -> f64 { x.sqrt() }

/// `x ** y` y Math.pow de JavaScript.
#[inline]
pub fn pow(x: f64, y: f64) -> f64 {
    if y.is_nan() { return f64::NAN; }
    if y.is_infinite() && (x == 1.0 || x == -1.0) { return f64::NAN; }
    // V8 atajos medidos contra Electron 45 (V8 15.6): y == 2 da x*x y y == 0.5 da la raíz.
    if y == 2.0 { return x * x; }
    if y == 0.5 { if x == f64::NEG_INFINITY { return f64::INFINITY; } if x == 0.0 { return 0.0; } return x.sqrt(); }
    crate::glibc_pow::pow(x, y)
}

/// Math.hypot de V8: normaliza por el mayor y suma con Kahan.
pub fn hypot(v: &[f64]) -> f64 {
    let mut max = 0.0f64; let mut nan = false;
    let mut abs = [0.0f64; 8];
    for (i, &x) in v.iter().enumerate() { if x.is_nan() { nan = true; } else { let a = x.abs(); abs[i] = a; if a > max { max = a; } } }
    if max == f64::INFINITY { return f64::INFINITY; }
    if nan { return f64::NAN; }
    if max == 0.0 { return 0.0; }
    let (mut sum, mut comp) = (0.0f64, 0.0f64);
    for i in 0..v.len() { let n = abs[i] / max; let s = n * n - comp; let p = sum + s; comp = (p - sum) - s; sum = p; }
    sum.sqrt() * max
}
#[inline] pub fn hypot2(a: f64, b: f64) -> f64 { hypot(&[a, b]) }
#[inline] pub fn hypot3(a: f64, b: f64, c: f64) -> f64 { hypot(&[a, b, c]) }

/// Math.round: hacia +∞ en los empates, exacto.
#[inline]
pub fn round(x: f64) -> f64 {
    if !x.is_finite() { return x; }
    let f = x.floor();
    let r = if x - f >= 0.5 { f + 1.0 } else { f };
    if r == 0.0 && (x < 0.0 || (x == 0.0 && x.is_sign_negative())) { -0.0 } else { r }
}
#[inline] pub fn abs(x: f64) -> f64 { x.abs() }
#[inline] pub fn floor(x: f64) -> f64 { x.floor() }
#[inline] pub fn ceil(x: f64) -> f64 { x.ceil() }
/// Math.max / Math.min con dos números (sin NaN en el núcleo; con NaN da NaN como JS).
#[inline] pub fn max(a: f64, b: f64) -> f64 { if a.is_nan() || b.is_nan() { f64::NAN } else if a > b { a } else if b > a { b } else if a == 0.0 && b == 0.0 { if a.is_sign_negative() { b } else { a } } else { a } }
#[inline] pub fn min(a: f64, b: f64) -> f64 { if a.is_nan() || b.is_nan() { f64::NAN } else if a < b { a } else if b < a { b } else if a == 0.0 && b == 0.0 { if a.is_sign_negative() { a } else { b } } else { a } }
/// Conversión a Float32 (Float32Array) como JS: redondeo al más cercano.
#[inline] pub fn f32r(x: f64) -> f64 { (x as f32) as f64 }

/// Number.prototype.toString() (forma más corta que vuelve al mismo número, reglas de exponente de JS).
pub fn num_str(x: f64) -> String {
    if x.is_nan() { return "NaN".into(); }
    if x == 0.0 { return "0".into(); }
    if x.is_infinite() { return if x > 0.0 { "Infinity".into() } else { "-Infinity".into() }; }
    let neg = x < 0.0;
    let mut buf = ryu::Buffer::new();
    let s = buf.format_finite(x.abs());
    // ryu da "d.ddde±X" o "ddd.ddd"; sacamos dígitos y exponente decimal
    let (mant, exp10): (String, i32) = if let Some(p) = s.find('e') { (s[..p].to_string(), s[p + 1..].parse().unwrap()) } else { (s.to_string(), 0) };
    let (ip, fp) = match mant.find('.') { Some(p) => (&mant[..p], &mant[p + 1..]), None => (&mant[..], "") };
    let mut digits: String = format!("{}{}", ip, fp);
    let mut n: i32 = ip.len() as i32 + exp10; // posición del punto decimal
    let lead = digits.len() - digits.trim_start_matches('0').len();
    digits = digits.trim_start_matches('0').to_string(); n -= lead as i32;
    let digits = digits.trim_end_matches('0').to_string();
    let k = digits.len() as i32;
    let mut out = String::new(); if neg { out.push('-'); }
    if k <= n && n <= 21 { out.push_str(&digits); for _ in 0..(n - k) { out.push('0'); } }
    else if 0 < n && n <= 21 { out.push_str(&digits[..n as usize]); out.push('.'); out.push_str(&digits[n as usize..]); }
    else if -6 < n && n <= 0 { out.push_str("0."); for _ in 0..(-n) { out.push('0'); } out.push_str(&digits); }
    else { let e = n - 1; out.push_str(&digits[..1]); if k > 1 { out.push('.'); out.push_str(&digits[1..]); } out.push('e'); out.push(if e >= 0 { '+' } else { '-' }); out.push_str(&e.abs().to_string()); }
    out
}

/// Number.prototype.toFixed(d) para |x| < 1e21: el entero n con n/10^d − x más cercano a 0, y el mayor en empate (exacto).
pub fn to_fixed(x: f64, d: usize) -> String {
    if x.is_nan() { return "NaN".into(); }
    if x.abs() >= 1e21 { return num_str(x); }
    let neg = x < 0.0; let ax = x.abs();
    // decimal exacto de ax: mantisa*2^e
    let bits = ax.to_bits(); let ex = ((bits >> 52) & 0x7ff) as i32; let mut m = bits & ((1u64 << 52) - 1);
    let e2 = if ex == 0 { -1074 } else { m |= 1u64 << 52; ex - 1075 };
    // valor = m * 2^e2 ; queremos round_half_up(m*2^e2*10^d)
    use num_bigint::BigUint;
    let ten_d = BigUint::from(10u32).pow(d as u32);
    let mut num = BigUint::from(m) * &ten_d;
    let n: BigUint = if e2 >= 0 { num <<= e2 as usize; num } else {
        let sh = (-e2) as usize; let q = &num >> sh; let rem = &num - (&q << sh); let half = BigUint::from(1u32) << (sh - 1);
        if rem >= half { q + 1u32 } else { q }
    };
    let mut s = n.to_string();
    if d > 0 { while s.len() <= d { s.insert(0, '0'); } s.insert(s.len() - d, '.'); }
    let zero = s.chars().all(|c| c == '0' || c == '.');
    if neg && !zero { s.insert(0, '-'); } else if neg && zero { s.insert(0, '-'); }
    s
}
