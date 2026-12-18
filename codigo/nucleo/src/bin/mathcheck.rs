use recrear_nucleo::jsm;
fn rd(p: &str) -> Vec<f64> { std::fs::read(p).unwrap().chunks(8).map(|c| f64::from_le_bytes(c.try_into().unwrap())).collect() }
fn main() {
    let d = "/tmp/work/mathtest/";
    let fs: Vec<(&str, usize, Box<dyn Fn(&[f64]) -> f64>)> = vec![
        ("cbrt", 1, Box::new(|a| jsm::cbrt(a[0]))), ("exp", 1, Box::new(|a| jsm::exp(a[0]))),
        ("pow24", 2, Box::new(|a| jsm::pow(a[0], a[1]))), ("powinv", 2, Box::new(|a| jsm::pow(a[0], a[1]))),
        ("pow3", 1, Box::new(|a| jsm::pow(a[0], 3.0))), ("pow2", 1, Box::new(|a| jsm::pow(a[0], 2.0))), ("pow7", 1, Box::new(|a| jsm::pow(a[0], 7.0))),
        ("sin", 1, Box::new(|a| jsm::sin(a[0]))), ("cos", 1, Box::new(|a| jsm::cos(a[0]))), ("acos", 1, Box::new(|a| jsm::acos(a[0]))),
        ("atan2", 2, Box::new(|a| jsm::atan2(a[0], a[1]))), ("hypot2", 2, Box::new(|a| jsm::hypot(a))), ("hypot3", 3, Box::new(|a| jsm::hypot(a))),
        ("sqrt", 1, Box::new(|a| jsm::sqrt(a[0]))), ("round", 1, Box::new(|a| jsm::round(a[0]))),
    ];
    for (n, ar, f) in fs {
        let i = rd(&format!("{d}{n}.in")); let o = rd(&format!("{d}{n}.out"));
        let mut bad = 0; let mut ex = None;
        for k in 0..o.len() { let r = f(&i[k * ar..k * ar + ar]); if r.to_bits() != o[k].to_bits() { bad += 1; if ex.is_none() { ex = Some((i[k * ar..k * ar + ar].to_vec(), o[k], r)); } } }
        println!("{n:8} {} distintos de {} {:?}", bad, o.len(), ex);
    }
}
