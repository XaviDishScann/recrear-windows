//! Metallic (Rust puro, lo que usa el núcleo) frente a CORE-MATH (C, la referencia): mismos bits en las 6 funciones.
//! En la comparación directa, RECREAR_MATES_N cambia cuántas entradas se prueban por función (por defecto 20 millones).

// La dependencia de referencia compila código C que clang-cl no acepta en MSVC.
// En todos los equipos se coteja la misma serie con los resultados obtenidos en Linux.
const N: u64 = 20_000_000;
fn azar(s: &mut u64) -> u64 {
    *s ^= *s << 13;
    *s ^= *s >> 7;
    *s ^= *s << 17;
    *s
}

fn casos(n: u64, mut probar: impl FnMut(f64, f64)) {
    let esp = [
        0.0,
        -0.0,
        1.0,
        -1.0,
        0.5,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NAN,
        f64::MIN_POSITIVE,
        5e-324,
        f64::MAX,
        709.782712893384,
        -745.1332191019411,
        std::f64::consts::PI,
        1e22,
        3.808490259193363e2,
    ];
    for &a in &esp {
        for &b in &esp {
            probar(a, b);
        }
    }
    let mut s = 0x9E3779B97F4A7C15u64;
    let u = |r: u64| r as f64 / u64::MAX as f64;
    for i in 0..n {
        let (r, r2) = (azar(&mut s), azar(&mut s));
        let (x, y) = match i % 4 {
            0 => (f64::from_bits(r), f64::from_bits(r2)),
            1 => (u(r) * 2.0 - 1.0, u(r2) * 2.0 - 1.0),
            2 => (u(r) * 1400.0 - 745.0, u(r2) * 1e4 - 5e3),
            _ => (u(r) * 20.0 - 10.0, u(r2) * 512.0 - 256.0),
        };
        probar(x, y);
    }
}

#[cfg(not(target_env = "msvc"))]
#[test]
fn metallic_igual_que_core_math() {
    let n: u64 = std::env::var("RECREAR_MATES_N")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(N);
    fn eq(a: f64, b: f64) -> bool {
        a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan())
    }
    let mut fallos = Vec::new();
    casos(n, |x, y| {
        let c = [
            ("cbrt", core_math::cbrt(x), metallic::cbrt(x)),
            ("exp", core_math::exp(x), metallic::exp(x)),
            ("sin", core_math::sin(x), metallic::sin(x)),
            ("cos", core_math::cos(x), metallic::cos(x)),
            ("acos", core_math::acos(x), metallic::acos(x)),
            ("atan2", core_math::atan2(y, x), metallic::atan2(y, x)),
        ];
        for (f, a, b) in c {
            if !eq(a, b) && fallos.len() < 20 {
                fallos.push(format!("{f}({x:e}, {y:e}): {a:e} y {b:e}"));
            }
        }
    });
    assert!(fallos.is_empty(), "{fallos:#?}");
}

// Orden fijo por par de entrada. La referencia no distingue las cargas de NaN,
// igual que la comparación directa, pero conserva el signo del cero.
fn huella(calcular: impl Fn(f64, f64) -> [f64; 6]) -> String {
    use sha2::{Digest, Sha256};
    let mut suma = Sha256::new();
    casos(N, |x, y| {
        let mut bloque = [0u8; 48];
        for (v, destino) in calcular(x, y).into_iter().zip(bloque.chunks_exact_mut(8)) {
            let bits = if v.is_nan() {
                0x7ff8000000000000
            } else {
                v.to_bits()
            };
            destino.copy_from_slice(&bits.to_le_bytes());
        }
        suma.update(bloque);
    });
    format!("{:x}", suma.finalize())
}
const REFERENCIA: &str = "5621bf6dc331533e4d2907098145c06bcbee6c5196dbd000ea0d2402cb6dbf4b";
#[test]
fn metallic_portable() {
    let actual = huella(|x, y| {
        [
            metallic::cbrt(x),
            metallic::exp(x),
            metallic::sin(x),
            metallic::cos(x),
            metallic::acos(x),
            metallic::atan2(y, x),
        ]
    });
    assert_eq!(actual, REFERENCIA);
}
#[cfg(not(target_env = "msvc"))]
#[test]
fn valida_referencia_con_core_math() {
    let original = huella(|x, y| {
        [
            core_math::cbrt(x),
            core_math::exp(x),
            core_math::sin(x),
            core_math::cos(x),
            core_math::acos(x),
            core_math::atan2(y, x),
        ]
    });
    assert_eq!(original, REFERENCIA);
}
