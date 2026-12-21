//! sonda_raya IMAGEN TEXTO CX CY ANCHO ALTO [GIRO]: lo que hace doc::sin_raya (la raya de un borde en un extremo de la
//! línea) y doc::alto_letra (el alto de la tinta de sus letras) con una caja dada, p. ej. la que dio el lector en Windows.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 7 { eprintln!("uso: sonda_raya IMAGEN TEXTO CX CY ANCHO ALTO [GIRO]"); std::process::exit(2); }
    let im = recrear_nucleo::entrada::abrir_archivo(std::path::Path::new(&a[1])).expect("imagen");
    let src = recrear_texto::lienzo::Img { w: im.w, h: im.h, rgba: im.rgba.clone() };
    let n = |k: usize| a[k].parse::<f64>().expect("número");
    let q = recrear_texto::ocr::Prop { text: a[2].clone(), cx: n(3), cy: n(4), w: n(5), h: n(6), ang: a.get(7).map_or(0.0, |s| s.parse().unwrap()), ..Default::default() };
    match recrear_texto::doc::sin_raya(&src, &q) {
        Some(r) => println!("raya: «{}» → «{}», caja {:.1},{:.1} {:.1}×{:.1} → {:.1},{:.1} {:.1}×{:.1}", q.text, r.text, q.cx, q.cy, q.w, q.h, r.cx, r.cy, r.w, r.h),
        None => println!("sin raya: «{}» se queda", q.text),
    }
    println!("alto de la tinta: {:?}", recrear_texto::doc::alto_letra(&src, &q));
}
