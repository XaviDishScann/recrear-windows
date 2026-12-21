//! Las dos caras de Inter (OFL) vienen con la aplicación. La prueba principal
//! también funciona en Windows y en CI sin catálogo de fuentes ni modelos.
use super::Catalogo;
use crate::editable::{Caja, EscenaDoc};
use std::{env, fs, path::PathBuf};

struct Carpeta(PathBuf);

impl Carpeta {
    fn nueva(nombre: &str) -> Self {
        let ruta = env::temp_dir().join(format!(
            "recrear-privada-{nombre}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&ruta).unwrap();
        Self(ruta)
    }
    fn catalogo(&self) -> Catalogo {
        Catalogo {
            familias: Catalogo::de_carpeta_privada(self.0.clone()),
        }
    }
}

impl Drop for Carpeta {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn comprobar(cat: &Catalogo, nombre: &str, peso: u16, cursiva: bool) {
    let familia = cat.familia(nombre).expect("Nombre interno de familia");
    assert!(!familia.incrustable);
    let cara = familia.cara_estilo(peso, cursiva).expect("Variante exacta");
    assert_eq!((cara.fam.as_str(), cara.wt), (nombre, peso));
    assert!(cara.trazo("AV", 24., 0., 0., 0.).bounds().width() > 0.);
    assert!(familia.archivos_cara(peso, cursiva).is_none());
    assert!(familia.archivos_cara(450, !cursiva).is_none());

    let mut caja = Caja::nueva(4., 30., nombre, peso, 24., "#112233", 0., "AV");
    caja.it = cursiva;
    let escena = EscenaDoc {
        w: 128.,
        h: 60.,
        background: "#FFFFFF".into(),
        piezas: vec![],
        cajas: vec![caja],
        doc: None,
        orig: None,
        masc: Default::default(),
        pend: vec![],
        n_fondo: 0,
        prob_texto: None,
    };
    let svg = crate::svg_editable::svg(&escena, cat);
    assert!(svg.contains(">AV</text>"));
    assert!(svg.contains(&format!("font-family=\"'{nombre}'\"")));
    if peso != 400 {
        assert!(svg.contains(&format!("font-weight=\"{peso}\"")));
    }
    assert_eq!(svg.contains("font-style=\"italic\""), cursiva);
    for prohibido in ["@font-face", "data:font", "base64,", "file://", "url("] {
        assert!(!svg.contains(prohibido), "Referencia privada en el SVG");
    }
}

#[test]
fn otf_privada_conserva_las_dos_variantes_sin_adjuntarlas_al_svg() {
    let carpeta = Carpeta::nueva("otf");
    let sub = carpeta.0.join("Tipografía propia");
    fs::create_dir(&sub).unwrap();
    // Nombres opacos. Tanto la familia como el peso deben provenir de las tablas.
    let inter = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../app/fuentes");
    fs::copy(inter.join("Inter-Regular.otf"), carpeta.0.join("a.OTF")).unwrap();
    fs::copy(inter.join("Inter-SemiBold.otf"), sub.join("b.otf")).unwrap();
    fs::write(sub.join("rota.ttf"), b"archivo incompleto").unwrap();
    let cat = carpeta.catalogo();
    assert_eq!(cat.familias.len(), 1);
    let f = cat.familia("Inter").unwrap();
    assert_eq!(f.pesos, [400, 600]);
    assert!(f.pesos_it.is_empty());
    assert!(f.cara_estilo(600, true).is_none());
    assert_eq!(f.cara_cerca(590, false).unwrap().wt, 600);
    comprobar(&cat, "Inter", 400, false);
    comprobar(&cat, "Inter", 600, false);
    // Control positivo. Inter permite incrustación si no se abrió como privada.
    let normal = Catalogo::de_carpetas(std::slice::from_ref(&carpeta.0));
    assert!(normal[0].archivos_cara(600, false).is_some());
}

#[test]
fn ttf_privada_conserva_negrita_cursiva_si_hay_una_cara_libre_local() {
    // El catálogo opcional de Recrear aporta una TTF al descomprimir Arimo.
    let arimo = env::var_os("RECREAR_FUENTES").and_then(|dir| {
        let cat = Catalogo::cargar(&PathBuf::from(dir));
        let fam = cat.familia("Arimo")?;
        if !fam.pesos_it.contains(&700) {
            return None;
        }
        fam.sfnt_latin(700, true)
    });
    let (nombre, datos) = if let Some(bytes) = arimo {
        ("Arimo", bytes)
    } else if let Some(bytes) = [
        PathBuf::from("/usr/share/fonts/truetype/dejavu"),
        PathBuf::from(env::var_os("WINDIR").unwrap_or_default()).join("Fonts"),
    ]
    .iter()
    .find_map(|d| fs::read(d.join("DejaVuSans-BoldOblique.ttf")).ok())
    {
        ("DejaVu Sans", bytes)
    } else {
        eprintln!("Sin Arimo ni DejaVu Sans oblicua libres en este equipo");
        return;
    };
    assert!(datos.starts_with(&[0, 1, 0, 0]));
    let carpeta = Carpeta::nueva("ttf");
    fs::write(carpeta.0.join("variante.TTF"), datos).unwrap();
    let cat = carpeta.catalogo();
    let f = cat.familia(nombre).unwrap();
    assert!(f.pesos.is_empty());
    assert_eq!(f.pesos_it, [700]);
    assert!(f.cara_estilo(700, false).is_none());
    comprobar(&cat, nombre, 700, true);
}
