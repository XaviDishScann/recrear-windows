//! comprobar_corpus imagen: para imágenes en las que «Precisión máxima» entera tarda horas, comprueba lo mismo por partes.
//! 1. «Recrear» (recreación + corrección exacta, solo_exacta) con el comparador de la CPU y luego con el de la GPU: el SVG
//!    tiene que salir igual (y se compara fuera con el de main).
//! 2. Cada comparación a tamaño real sobre el pintado de la recreación, en CPU y en GPU: mapa (umbral 0 y 1), distintos,
//!    corrección exacta, vecinos de exacta_robusta y vista Diferencias. Todo tiene que coincidir bit a bit.
//! Una línea JSON. Necesita RECREAR_GPU_MIN_PX=0 y, con una gráfica emulada, RECREAR_GPU_SOFTWARE=1.
use recrear_nucleo::comparar::{Cpu, Sesion};
use recrear_nucleo::{entrada, nucleo, precision};
use sha2::{Digest, Sha256};
use std::time::Instant;
fn ms(t: Instant) -> f64 { t.elapsed().as_secs_f64() * 1e3 }
fn main() {
    let p = std::env::args().nth(1).unwrap();
    let im = match entrada::abrir_archivo(std::path::Path::new(&p)) { Ok(i) => i, Err(e) => { println!("{{\"error\":{}}}", serde_json::to_string(&e).unwrap()); return } };
    let r = match entrada::recrear("x", &im, &nucleo::Opts { jpeg: im.jpeg, tol_poli: 0.02, nb: 8, planas: false }) { Ok(r) => r, Err(e) => { println!("{{\"error\":{}}}", serde_json::to_string(&e).unwrap()); return } };
    let (w, h) = (im.w, im.h);
    // 1. «Recrear» con la CPU (sin comparador instalado: el código de siempre)
    let mut sc = precision::Escena::de(&r);
    let t = Instant::now(); let l = precision::solo_exacta(&mut sc, &im.rgba); let ms_cpu = ms(t);
    let sha_cpu = format!("{:x}", Sha256::digest(sc.svg().as_bytes()));
    let n = recrear_gpu::enchufe::instalar().expect("sin GPU");
    let mut sg = precision::Escena::de(&r);
    let t = Instant::now(); let lg = precision::solo_exacta(&mut sg, &im.rgba); let ms_gpu = ms(t);
    let sha_gpu = format!("{:x}", Sha256::digest(sg.svg().as_bytes()));
    // 2. cada comparación por separado, sobre el pintado sin corregir
    let sc0 = precision::Escena::de(&r);
    let (rl, rs) = precision::pintar_ambos(&sc0);
    let c = Cpu { original: &im.rgba };
    let g = recrear_gpu::Gpu::sin_comprobar().unwrap();
    let o = g.subir(&im.rgba, w, h);
    let mut iguales = Vec::new();
    for thr in [0u32, 1] {
        let (mc, nc) = c.mapa(&rl, thr as i32); let mg = g.mapa(&o, &rl, thr);
        iguales.push(mg.bytes() == mc && mg.cuenta == nc && g.distintos(&o, &rl, thr) == c.distintos(&rl, thr as i32));
    }
    iguales.push(g.corregir(&o, &rl, &rs).bytes() == c.corregir(&rl, &rs));
    iguales.push(g.vecinos(&rl, &im.rgba, w, h).bytes() == recrear_gpu::cpu::vecinos(&rl, &im.rgba, w, h));
    iguales.push(g.diferencias(&im.rgba, &rl, w, h) == recrear_gpu::cpu::diferencias(&im.rgba, &rl));
    println!("{{\"w\":{w},\"h\":{h},\"gpu\":\"{n}\",\"sha_cpu\":\"{sha_cpu}\",\"sha_gpu\":\"{sha_gpu}\",\"quedan\":[{},{},{},{}],\"pixeles\":[{},{}],\"ms_cpu\":{ms_cpu:.0},\"ms_gpu\":{ms_gpu:.0},\"partes\":{:?},\"todo_igual\":{}}}",
        l.quedan, l.quedan_svg, lg.quedan, lg.quedan_svg, l.pixeles, lg.pixeles, iguales, sha_cpu == sha_gpu && iguales.iter().all(|&b| b) && l.pixeles == lg.pixeles);
}
