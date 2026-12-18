//! chdec imagen salida.raw — abre como Chrome 153 y escribe u32le w, h + RGBA (sobre blanco)
fn main() {
    let a: Vec<String> = std::env::args().collect();
    match recrear_nucleo::chrome_dec::abrir(&std::fs::read(&a[1]).unwrap()) {
        Ok(d) => { let mut o = (d.w as u32).to_le_bytes().to_vec(); o.extend((d.h as u32).to_le_bytes()); o.extend(&d.rgba); std::fs::write(&a[2], o).unwrap(); eprintln!("{} {}x{} completa={}", d.formato, d.w, d.h, d.completa); }
        Err(e) => { eprintln!("no se puede abrir: {e}"); std::process::exit(2); }
    }
}
