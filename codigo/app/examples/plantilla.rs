use recrear_app::{nativa, plantilla, trabajo};
fn main() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let salida = args.next().ok_or("Falta el nombre de la copia")?;
    let archivos: Vec<_> = args.map(std::path::PathBuf::from).collect();
    let f = plantilla::cargar(&archivos)?;
    nativa::guardar_copia(
        std::path::Path::new(&salida),
        &trabajo::png_rgba(f.w, f.h, &f.rgba)?,
    )?;
    println!("{:?} · {} sin mayoría", f.offsets, f.sin_acuerdo);
    Ok(())
}
