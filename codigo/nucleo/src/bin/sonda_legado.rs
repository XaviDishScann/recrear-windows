//! Diagnóstico: srcTile emulado (teselas.rs) frente a capturas de Chrome 153.
//! Uso: sonda_legado IMAGEN [x y w h k REF.raw]...   (REF.raw = u32 ancho, u32 alto, RGBA de getImageData)
//! Las teselas se piden en orden tras el dibujo de setup(), como en la página (la caché de cc depende del orden).
use recrear_nucleo::teselas::{CacheCc, Px};
fn cmp(a: &[u8], b: &[u8]) -> (usize, i32) { let mut d = 0; let mut m = 0; for i in 0..a.len() / 4 { let x = (0..4).map(|c| (a[4 * i + c] as i32 - b[4 * i + c] as i32).abs()).max().unwrap(); if x > 0 { d += 1; m = m.max(x); } } (d, m) }
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let ruta = std::path::Path::new(&a[1]);
    let im = recrear_nucleo::entrada::abrir_archivo(ruta).unwrap();
    let img = Px { w: im.w, h: im.h, d: im.premul.clone().unwrap_or_else(|| im.rgba.clone()) };
    let bytes = std::fs::read(ruta).unwrap();
    let mut cache = CacheCc::nueva(img.clone(), im.jpeg.then(|| bytes.clone()), im.ori);
    if std::env::var("SIN_SETUP").is_err() { cache.setup(false, false); }
    let (mut ok, mut tot) = (0, 0);
    for g in a[2..].chunks(6) {
        let p: Vec<f64> = (0..5).map(|i| g[i].parse().unwrap()).collect();
        let r = std::fs::read(&g[5]).unwrap();
        let (rw, rh) = (u32::from_le_bytes(r[0..4].try_into().unwrap()) as usize, u32::from_le_bytes(r[4..8].try_into().unwrap()) as usize);
        let t = cache.src_tile(p[0], p[1], p[2], p[3], p[4]);
        assert_eq!((t.w, t.h), (rw, rh));
        let (d, m) = cmp(&t.d, &r[8..]);
        tot += 1; if d == 0 { ok += 1; }
        println!("{} k={} {}x{}: {} px distintos (máx {})", g[5], p[4], rw, rh, d, m);
        if let Ok(f) = std::env::var("VOLCAR") { let mut o = Vec::new(); o.extend((rw as u32).to_le_bytes()); o.extend((rh as u32).to_le_bytes()); o.extend(&t.d); std::fs::write(format!("{f}_{}.raw", g[4]), o).unwrap(); }
    }
    println!("idénticas {ok}/{tot}");
}
