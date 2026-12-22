//! Robustez ante archivos dañados o manipulados: miles de variantes de PNG, JPG y TIFF reales (cortadas, con bytes
//! cambiados, con la cabecera o los tamaños alterados) tienen que dar Ok o un error para el usuario, nunca un pánico ni
//! un cierre. Las variantes salen de una semilla fija: la prueba es la misma en cada máquina y en cada ejecución.
//! Las que se abren y son pequeñas se recrean también: `entrada::recrear` puede fallar con un mensaje, no cerrarse.
//! RECREAR_ROTOS_N cambia cuántas variantes por archivo (por defecto 400). Vive en la app (y no en el núcleo) porque las
//! pruebas del núcleo arrastran core-math, que en Windows no compila con clang-cl; la app ya compila sus pruebas allí.
use recrear_nucleo::{entrada, nucleo};

/// xorshift64*: números al azar reproducibles, sin dependencias.
struct Azar(u64);
impl Azar {
    fn sig(&mut self) -> u64 { self.0 ^= self.0 >> 12; self.0 ^= self.0 << 25; self.0 ^= self.0 >> 27; self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) }
    fn hasta(&mut self, n: usize) -> usize { (self.sig() % n.max(1) as u64) as usize }
}

fn variante(orig: &[u8], az: &mut Azar) -> Vec<u8> {
    let mut b = orig.to_vec();
    match az.hasta(6) {
        // cortado
        0 => { let n = az.hasta(b.len()); b.truncate(n); }
        // unos pocos bytes cambiados en cualquier sitio
        1 => { for _ in 0..1 + az.hasta(8) { let i = az.hasta(b.len()); b[i] = az.sig() as u8; } }
        // la cabecera (donde están tamaños, tipos y tablas) muy alterada
        2 => { let lim = b.len().min(512); for _ in 0..1 + az.hasta(16) { let i = az.hasta(lim); b[i] = az.sig() as u8; } }
        // un trozo repetido o borrado (longitudes de bloque que ya no cuadran)
        3 => { let i = az.hasta(b.len()); let n = az.hasta(64).min(b.len() - i); if az.hasta(2) == 0 { b.drain(i..i + n); } else { let t: Vec<u8> = b[i..i + n].to_vec(); b.splice(i..i, t); } }
        // tamaños enormes o cero en los 4 bytes de algún sitio de la cabecera
        4 => { let lim = b.len().min(256).saturating_sub(4); if lim > 0 { let i = az.hasta(lim); let v: [u8; 4] = match az.hasta(3) { 0 => [0xFF; 4], 1 => [0; 4], _ => [0x7F, 0xFF, 0xFF, 0xFF] }; b[i..i + 4].copy_from_slice(&v); } }
        // basura del mismo tamaño tras la firma
        _ => { for x in b.iter_mut().skip(16) { *x = az.sig() as u8; } }
    }
    b
}

#[test]
fn archivos_rotos_no_cierran_la_app() {
    let semillas = [
        ("openmoji_castillo.png", include_bytes!("../comprobar/openmoji_castillo.png").to_vec()),
        ("castillo_foto.jpg", include_bytes!("../comprobar/castillo_foto.jpg").to_vec()),
        ("castillo.tif", include_bytes!("../comprobar/castillo.tif").to_vec()),
        ("punto_1x1.png", recrear_app::trabajo::png_rgba(1, 1, &[0, 0, 0, 255]).unwrap()),
    ];
    let n: usize = std::env::var("RECREAR_ROTOS_N").ok().and_then(|v| v.parse().ok()).unwrap_or(400);
    let mut az = Azar(0x5EED_2026_1219_0001);
    let (mut abiertos, mut errores, mut recreados) = (0usize, 0usize, 0usize);
    let mut panicos: Vec<String> = Vec::new();
    for (ruta, orig) in semillas {
        for k in 0..n {
            let b = variante(&orig, &mut az);
            let r = entrada::atrapar(|| entrada::abrir_con_nombre(ruta, &b));
            match r {
                Err(e) => panicos.push(format!("{ruta} variante {k} ({} bytes): pánico al abrir: {}", b.len(), entrada::texto_panico(&*e))),
                Ok(Err(_)) => errores += 1,
                Ok(Ok(im)) => {
                    abiertos += 1;
                    if im.rgba.len() != im.w * im.h * 4 { panicos.push(format!("{ruta} variante {k}: imagen de {}×{} con {} bytes", im.w, im.h, im.rgba.len())); continue; }
                    // las pequeñas se recrean: puede salir un error para el usuario, nunca un pánico que escape
                    if im.w * im.h <= 120_000 && k % 8 == 0 {
                        let o = nucleo::Opts { jpeg: im.jpeg, tol_poli: 0.02, nb: 8, planas: false };
                        match entrada::atrapar(|| entrada::recrear(ruta, &im, &o)) {
                            Err(e) => panicos.push(format!("{ruta} variante {k}: pánico al recrear: {}", entrada::texto_panico(&*e))),
                            // recrear atrapa sus pánicos y los da como «fallo interno»: también cuentan como fallo del motor
                            Ok(Err(m)) if m.contains("fallo interno") => panicos.push(format!("{ruta} variante {k}: {m}")),
                            Ok(_) => recreados += 1,
                        }
                    }
                }
            }
        }
    }
    println!("{} variantes: {abiertos} se abren, {errores} dan un error para el usuario, {recreados} recreadas, {} pánicos", 4 * n, panicos.len());
    for p in panicos.iter().take(20) { println!("  {p}"); }
    assert!(panicos.is_empty(), "{} variantes rompieron la app", panicos.len());
}
