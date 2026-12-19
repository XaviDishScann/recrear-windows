//! gpu_info: qué gráfica encuentra la app y si pasa la comprobación de arranque contra la CPU.
fn main() {
    let t = std::time::Instant::now();
    match recrear_gpu::Gpu::sin_comprobar() {
        None => println!("{{\"gpu\":null}}"),
        Some(g) => { let ok = g.autoprueba(); println!("{{\"gpu\":\"{}\",\"autoprueba\":{},\"ms\":{}}}", g.describe(), ok, t.elapsed().as_millis()); }
    }
}
