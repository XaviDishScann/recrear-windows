// sonda_tipo FUENTES IMAGEN VERDAD.json : el buscador de tipografía sobre cada línea de un documento del corpus,
// con la caja verdadera ensanchada 4 px; compara la familia, el grosor y el tamaño con la verdad.
use recrear_texto::fuentes::Catalogo;
use recrear_texto::lienzo::Img;
use recrear_texto::tipografia::{fit_text, Fam};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let t0 = std::time::Instant::now();
    let cat = Catalogo::cargar(std::path::Path::new(&a[1]));
    let fams: Vec<Fam> = cat.familias.iter().map(Fam::de).collect();
    let im = recrear_nucleo::entrada::abrir_archivo(std::path::Path::new(&a[2])).unwrap();
    let src = Img { w: im.w, h: im.h, rgba: im.rgba };
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&a[3]).unwrap()).unwrap();
    eprintln!("catálogo {} familias, {:?}", fams.len(), t0.elapsed());
    let (mut ok_f, mut ok_fw, mut n) = (0, 0, 0);
    for l in v["lineas"].as_array().unwrap() {
        if l["angulo"].as_f64().unwrap_or(0.0).abs() > 0.01 { continue; }
        let c: Vec<f64> = l["caja"].as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect();
        let (rx, ry, rw, rh) = (c[0] - 4.0, c[1] - 4.0, c[2] - c[0] + 8.0, c[3] - c[1] + 8.0);
        let txt = l["texto"].as_str().unwrap();
        let t1 = std::time::Instant::now();
        let e = fit_text(&src, rx, ry, rw, rh, txt, &fams, false);
        let dt = t1.elapsed();
        let vf = l["fuente"].as_str().unwrap(); let vw = l["peso"].as_u64().unwrap(); let vs = l["tamano_px"].as_f64().unwrap();
        n += 1;
        if let Some(b) = e.list.first() {
            let f = b.nombre() == vf; let fw = f && b.wt as u64 == vw;
            if f { ok_f += 1; } if fw { ok_fw += 1; }
            println!("{} {} | verdad {vf} {vw} {vs} | sale {} {} {:.2} sp {:.2} nota {:.4} | {:?} | {}", if fw { "✓" } else if f { "~" } else { "✗" }, n, b.nombre(), b.wt, b.size, b.sp, b.sc, dt, txt.chars().take(40).collect::<String>());
        } else { println!("✗ {n} sin candidata | {txt}"); }
    }
    println!("familia {ok_f}/{n}, familia y grosor {ok_fw}/{n}, total {:?}", t0.elapsed());
}
