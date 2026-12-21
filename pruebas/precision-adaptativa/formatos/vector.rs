//! Abre un SVG o un PDF por la misma ruta que la aplicación con nivel explícito.
use recrear_app::formatos;
use std::{env, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args_os().skip(1).map(PathBuf::from);
    let entrada = args.next().ok_or("Falta imagen")?;
    let salida = args.next().ok_or("Falta carpeta de salida")?;
    let nivel: u8 = args.next().ok_or("Falta nivel")?.to_string_lossy().parse()?;
    let nombre = entrada.file_name().ok_or("Falta nombre")?.to_string_lossy();
    let datos = fs::read(&entrada)?;
    let fuentes = PathBuf::from(env::var_os("RECREAR_FUENTES").ok_or("Falta RECREAR_FUENTES")?);
    let a = formatos::abrir_con_muestreo(&nombre, &datos, 0, &fuentes, nivel)
        .ok_or("Formato ajeno al lector vectorial")??;
    fs::create_dir(&salida)?;
    let txt = a.texto_pdf.as_ref().map(|capa| format!("{:?}", capa.tramos)).unwrap_or_default();
    fs::write(salida.join("tramos.txt"), txt)?;
    fs::write(salida.join("entrada.rgba"), &a.im.rgba)?;
    fs::write(
        salida.join("resumen.tsv"),
        format!("{}\t{}\t{}\t{}\n", a.im.w, a.im.h, a.ppp, a.muestreo),
    )?;
    Ok(())
}
