//! recrear_zip imagen.(png|jpg) salida.zip: recrea como la app y guarda «Descargar todo (.zip)».
use recrear_nucleo::{entrada, exportar, nucleo};
fn main() {
    recrear_nucleo::cpu::relanzar_si_conviene();
    let a: Vec<String> = std::env::args().collect();
    let ruta = std::path::Path::new(&a[1]);
    let bytes = std::fs::read(ruta).unwrap_or_default();
    let im = match entrada::abrir_archivo(ruta) { Ok(i) => i, Err(e) => { eprintln!("{e}"); std::process::exit(2) } };
    let nombre = ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let r = match entrada::recrear(&nombre, &im, &nucleo::Opts { jpeg: im.jpeg, tol_poli: 0.02, nb: 8, planas: false }) { Ok(r) => r, Err(e) => { eprintln!("{e}"); std::process::exit(2) } };
    let z = exportar::zip(&r, &nombre, exportar::dpi_de(&bytes), &exportar::ahora_iso());
    std::fs::write(&a[2], z).unwrap();
    println!("{}", exportar::nombre_zip(&nombre));
}
