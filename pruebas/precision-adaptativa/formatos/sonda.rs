//! Sonda externa. La interfaz de escritorio llama a estas mismas funciones.
use recrear_app::trabajo::{self, Modo, Motor};
use std::{env, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args_os().collect();
    if !(args.len() == 3 || (args.len() == 4 && args[3] == "--solo-abrir")) {
        return Err("se necesitan una imagen y un directorio de salida nuevo".into());
    }
    let ruta = PathBuf::from(&args[1]);
    let destino = PathBuf::from(&args[2]);
    fs::create_dir(&destino)?;
    let d = trabajo::abrir(&ruta)?;
    let (w, h) = (d.im.w, d.im.h);
    fs::write(destino.join("entrada.rgba"), &d.im.rgba)?;
    if args.len() == 4 {
        fs::write(destino.join("resumen.tsv"), format!("{w}\t{h}\t{}\n", d.dpi))?;
        return Ok(());
    }
    let r = trabajo::recrear(&d, Motor::Fiel, Modo::Exacta)?;
    if r.motor != Motor::Fiel || r.aviso.is_some() {
        return Err(format!("motor inesperado o aviso {:?} {:?}", r.motor, r.aviso).into());
    }
    let svg = trabajo::pintar_con_resvg(&r.svg, w.try_into()?, h.try_into()?)?;
    fs::write(destino.join("lienzo.rgba"), &r.pintado)?;
    fs::write(destino.join("resvg.rgba"), svg)?;
    fs::write(destino.join("exportado.png"), trabajo::png(&d, &r)?)?;
    fs::write(destino.join("exportado.svg"), &r.svg)?;
    fs::write(
        destino.join("resumen.tsv"),
        format!(
            "{w}\t{h}\t{}\t{}\t{}\t{}\n",
            d.dpi, r.nota_formas, r.corregidos, r.piezas
        ),
    )?;
    Ok(())
}
