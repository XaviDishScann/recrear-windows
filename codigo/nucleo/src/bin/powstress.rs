// Compara jsm::pow con el pow de la glibc del sistema (el mismo que usa V8) en muchos pares al azar.
use recrear_nucleo::jsm;
fn main() {
    let mut s: u64 = 0x9E3779B97F4A7C15; let mut bad = 0u64; let n: u64 = std::env::args().nth(1).map(|v| v.parse().unwrap()).unwrap_or(20_000_000);
    let mut next = || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s };
    for i in 0..n {
        let (x, y) = match i % 5 {
            0 => (f64::from_bits(next()), f64::from_bits(next())),
            1 => ((next() >> 11) as f64 / (1u64 << 53) as f64 * 2.0, ((next() >> 11) as f64 / (1u64 << 53) as f64 - 0.5) * 20.0),
            2 => ((next() >> 11) as f64 / (1u64 << 53) as f64, 2.4),
            3 => ((next() >> 11) as f64 / (1u64 << 53) as f64, 1.0 / 2.4),
            _ => (((next() >> 11) as f64 / (1u64 << 53) as f64 - 0.5) * 1000.0, (next() % 9) as f64),
        };
        let a = jsm::pow(x, y); let b = std::hint::black_box(x).powf(std::hint::black_box(y));
        if a.to_bits() != b.to_bits() && !(a.is_nan() && b.is_nan()) { bad += 1; if bad < 10 { eprintln!("x={x:e} y={y:e} mio={a:e} glibc={b:e}"); } }
    }
    println!("{n} pares, {bad} distintos");
}
