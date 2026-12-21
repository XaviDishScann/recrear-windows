//! sonda_red ENTRA.ppm HUECO.pgm SALE.ppm: pasa una ventana y su hueco por la red de relleno (relleno_nn) tal cual.
fn lee(p: &str) -> (usize, usize, Vec<u8>, usize) {
    let b = std::fs::read(p).unwrap(); let mut campos = vec![]; let mut i = 0;
    while campos.len() < 4 { while b[i].is_ascii_whitespace() { i += 1; } let s = i; while !b[i].is_ascii_whitespace() { i += 1; } campos.push(String::from_utf8_lossy(&b[s..i]).to_string()); }
    i += 1; let (w, h) = (campos[1].parse().unwrap(), campos[2].parse().unwrap()); let c = if campos[0] == "P6" { 3 } else { 1 };
    (w, h, b[i..].to_vec(), c)
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (w, h, img, _) = lee(&a[1]); let (_, _, m, _) = lee(&a[2]);
    let rgba: Vec<u8> = (0..w * h).flat_map(|i| [img[3 * i], img[3 * i + 1], img[3 * i + 2], 255]).collect();
    let hueco: Vec<u8> = m.iter().map(|&v| (v > 127) as u8).collect();
    let red = recrear_texto::relleno_nn::global().expect("sin modelo");
    let r = red.rellenar(&rgba, w, h, &hueco).expect("la red no pudo");
    let mut o = format!("P6 {w} {h} 255\n").into_bytes(); for i in 0..w * h { for q in 0..3 { o.push(r[3 * i + q].clamp(0.0, 255.0) as u8); } }
    std::fs::write(&a[3], o).unwrap();
    let (mut s, mut n) = ([0f64; 3], 0f64); for i in 0..w * h { if hueco[i] != 0 { for q in 0..3 { s[q] += r[3 * i + q] as f64; } n += 1.0; } }
    println!("media en el hueco ({n} px): {:.0} {:.0} {:.0}", s[0] / n, s[1] / n, s[2] / n);
}
