//! El manifiesto de Windows de Recrear.exe (y de las otras herramientas del paquete): página de códigos UTF-8 (una carpeta
//! con «ñ», tildes u otro alfabeto llega bien a las librerías de C, como Tesseract), PPP por monitor, rutas largas,
//! controles comunes v6 y sin elevación (asInvoker). En los demás sistemas no hace nada.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_manifest::embed_manifest(embed_manifest::new_manifest("Recrear")).expect("no pude incrustar el manifiesto de Windows");
    }
}
