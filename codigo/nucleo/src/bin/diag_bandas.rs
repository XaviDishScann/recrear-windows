use recrear_nucleo::{entrada, nucleo, pintor, precision};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let im = entrada::abrir(&std::fs::read(&a[1]).unwrap()).unwrap();
    let r = nucleo::analyze_single(&im.rgba, im.w, im.h, &nucleo::Opts { jpeg: im.jpeg, tol_poli: 0.02, nb: 8, planas: false });
    let sc = precision::Escena::de(&r);
    let (b, f) = (precision::pintar(&sc, false), pintor::pintar_modo(&r, false));
    let mut filas = std::collections::BTreeMap::new();
    for i in 0..im.w * im.h { if b[4 * i..4 * i + 3] != f[4 * i..4 * i + 3] { *filas.entry(i / im.w).or_insert(0) += 1; } }
    println!("{:?}", filas.iter().take(40).collect::<Vec<_>>()); println!("total filas {}", filas.len());
}
