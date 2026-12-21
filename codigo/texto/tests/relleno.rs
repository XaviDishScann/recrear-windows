//! La red de relleno (MI-GAN) con la tract del crate: pasa su autoprueba (un fondo liso con grano y un hueco vuelve a
//! su color). RECREAR_MODELOS: la carpeta de los modelos (sin ella no se prueba).
#[test]
fn relleno_pasa_su_autoprueba() {
    if std::env::var_os("RECREAR_MODELOS").is_none() { println!("sin RECREAR_MODELOS: no se prueba"); return }
    let r = recrear_texto::relleno_nn::RellenoNn::cargar(&recrear_texto::lector_nn::carpeta()).expect("no carga migan.onnx");
    assert!(r.autoprueba(), "MI-GAN no pasa su autoprueba");
}
