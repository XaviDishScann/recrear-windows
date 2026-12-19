//! bench_etapas imagen [--pm]: cuánto tarda cada etapa de comparación en la CPU (como hoy) y en la GPU, y si dan lo mismo.
//! Con --pm también corre «Precisión máxima» entera (CPU) para ver qué parte del total son las comparaciones.
use recrear_nucleo::{entrada, nucleo, pintor, precision};
use std::time::Instant;
fn ms(t: Instant) -> f64 { t.elapsed().as_secs_f64() * 1000.0 }
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let im = entrada::abrir_archivo(std::path::Path::new(&a[1])).expect("abrir");
    let (w, h) = (im.w, im.h);
    let nombre = std::path::Path::new(&a[1]).file_name().unwrap().to_string_lossy().into_owned();
    let t = Instant::now();
    let r = entrada::recrear(&nombre, &im, &nucleo::Opts { jpeg: im.jpeg, tol_poli: 0.02, nb: 8, planas: false }).expect("recrear");
    let ms_rec = ms(t);
    let mut sc = precision::Escena::de(&r);
    let t = Instant::now(); let px = precision::pintar(&sc, false); let ms_pintar = ms(t);
    let t = Instant::now(); let (rl, rs) = precision::pintar_ambos(&sc); let ms_ambos = ms(t);
    // CPU, como hoy
    let t = Instant::now(); let (m, malos) = recrear_gpu::cpu::mapa(&px, &im.rgba, 1); let c_mapa = ms(t);
    let t = Instant::now();
    let mut ii = vec![0u32; (w + 1) * (h + 1)];
    for y in 0..h { let mut f = 0u32; for x in 0..w { f += m[y * w + x] as u32; ii[(y + 1) * (w + 1) + x + 1] = ii[y * (w + 1) + x + 1] + f; } }
    let c_integral = ms(t);
    let t = Instant::now(); let (_, nd) = recrear_gpu::cpu::mapa(&px, &im.rgba, 0); let c_dist = ms(t);
    let t = Instant::now(); let (mc, nc) = recrear_gpu::cpu::corregir(&im.rgba, &rl, &rs); let c_corr = ms(t);
    let t = Instant::now(); let nota = pintor::nota(&px, &im.rgba, 0.0, true); let c_nota = ms(t);
    let t = Instant::now(); let dif = recrear_gpu::cpu::diferencias(&im.rgba, &px); let c_dif = ms(t);
    let t = Instant::now(); let vc = recrear_gpu::cpu::vecinos(&px, &im.rgba, w, h); let c_vec = ms(t);
    let mut out = format!("{{\"img\":\"{}\",\"w\":{},\"h\":{},\"hilos\":{},\"ms_recrear\":{:.0},\"ms_pintar\":{:.1},\"ms_pintar_ambos\":{:.1},\"cpu\":{{\"mapa\":{:.2},\"integral\":{:.2},\"distintos\":{:.2},\"corregir\":{:.2},\"nota\":{:.2},\"diferencias\":{:.2},\"vecinos\":{:.2}}}",
        nombre.replace('"', "'"), w, h, rayon::current_num_threads(), ms_rec, ms_pintar, ms_ambos, c_mapa, c_integral, c_dist, c_corr, c_nota, c_dif, c_vec);
    if let Some(g) = recrear_gpu::Gpu::sin_comprobar() {
        let t = Instant::now(); let o = g.subir(&im.rgba, w, h); let g_subir = ms(t);
        let t = Instant::now(); let gm = g.mapa(&o, &px, 1); let mb = gm.bytes(); let g_mapa = ms(t);
        let t = Instant::now(); let gd = g.distintos(&o, &px, 0); let g_dist = ms(t);
        let t = Instant::now(); let gc = g.corregir(&o, &rl, &rs); let gcb = gc.bytes(); let g_corr = ms(t);
        let t = Instant::now(); let gn = g.distintos(&o, &px, 0); let gnota = (w * h - gn) as f64 / (w * h) as f64 * 100.0; let g_nota = ms(t);
        let t = Instant::now(); let gdif = g.diferencias(&im.rgba, &px, w, h); let g_dif = ms(t);
        let t = Instant::now(); let gv = g.vecinos(&px, &im.rgba, w, h).bytes(); let g_vec = ms(t);
        let igual = mb == m && gm.cuenta == malos && gd == nd && gcb == mc && gc.cuenta == nc && gnota == nota && gdif == dif && gv == vc;
        out += &format!(",\"gpu\":{{\"nombre\":\"{}\",\"subir\":{:.2},\"mapa\":{:.2},\"distintos\":{:.2},\"corregir\":{:.2},\"nota\":{:.2},\"diferencias\":{:.2},\"vecinos\":{:.2}}},\"igual\":{}",
            g.describe(), g_subir, g_mapa, g_dist, g_corr, g_nota, g_dif, g_vec, igual);
    }
    if a.iter().any(|s| s == "--pm") {
        let t = Instant::now(); let l = precision::precision_maxima(&mut sc, &im.rgba, 0.0); let ms_pm = ms(t);
        out += &format!(",\"pm\":{{\"ms\":{:.0},\"ms_afinado\":{},\"ms_exacta\":{},\"rondas\":{},\"malos0\":{},\"quedan\":{},\"quedan_svg\":{}}}", ms_pm, l.ms_afinado, l.ms_exacta, l.rondas, l.malos0, l.quedan, l.quedan_svg);
    }
    println!("{out}}}");
}
