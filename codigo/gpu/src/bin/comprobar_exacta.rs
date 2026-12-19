//! comprobar_exacta imagen...: exacta_robusta (la corrección del motor anterior) con la máscara de la CPU y con la de la
//! GPU: tienen que salir los mismos tramos. Imprime una línea por imagen.
use recrear_nucleo::{entrada, nucleo, pintor, precision};
fn main() {
    let rutas: Vec<String> = std::env::args().skip(1).collect();
    let casos: Vec<_> = rutas.iter().filter_map(|p| {
        let im = entrada::abrir_archivo(std::path::Path::new(p)).ok()?;
        let r = entrada::recrear("x.png", &im, &nucleo::Opts { jpeg: im.jpeg, tol_poli: 0.02, nb: 8, planas: false }).ok()?;
        let base = pintor::pintar(&r);
        let t = std::time::Instant::now(); let cpu = precision::exacta_robusta(&base, &im.rgba, im.w, im.h); let ms = t.elapsed().as_secs_f64() * 1e3;
        Some((p.clone(), im, base, cpu, ms))
    }).collect();
    let n = recrear_gpu::enchufe::instalar().unwrap_or_else(|| { eprintln!("sin GPU"); std::process::exit(2) });
    let mut mal = 0;
    for (p, im, base, cpu, ms_c) in casos {
        let t = std::time::Instant::now(); let gpu = precision::exacta_robusta(&base, &im.rgba, im.w, im.h); let ms_g = t.elapsed().as_secs_f64() * 1e3;
        let ok = gpu == cpu; if !ok { mal += 1; }
        println!("{}\t{}×{}\t{}\tcpu {:.1} ms\tgpu {:.1} ms\t{}", if ok { "igual" } else { "DISTINTO" }, im.w, im.h, cpu.iter().map(|e| e.1.len() / 3).sum::<usize>(), ms_c, ms_g, p);
    }
    eprintln!("{n}: {mal} distintos"); std::process::exit(if mal > 0 { 1 } else { 0 });
}
