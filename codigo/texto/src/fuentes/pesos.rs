//! Instancias precisas para el editor. Las búsquedas discretas conservan sus
//! propios archivos, caché y métricas.
use super::{
    Arc, Cara, Familia, Font, FsPath, Glifo, HashMap, Mutex, OnceLock, Path, PathBuf, PathBuilder,
    Trozo,
};
use harfrust::Tag;
use read_fonts::TableProvider;
use skia_safe::{Paint, PaintJoin, PaintStyle, PathOp, path_utils};

/// Radio en em respecto al diseño disponible. La arctangente conserva la
/// pendiente de 0,0001 em por unidad junto al original. Su derivada sigue
/// siendo positiva al alejarse del estilo, incluso con una sola cara.
fn radio_sintetico(peso: f64, base: f64) -> f64 {
    let delta = (peso - base) * 0.0001;
    let limite = if delta < 0. { 0.020 } else { 0.045 };
    let escala = limite * std::f64::consts::FRAC_2_PI;
    escala * (delta / escala).atan()
}

struct Variable {
    font: Font,
    datos: Arc<Vec<u8>>,
    rango: (f64, f64),
}

#[derive(Default)]
pub(super) struct Pesos {
    pub(super) archivos: [Option<(PathBuf, u32)>; 2],
    variables: [OnceLock<Option<Variable>>; 2],
    recientes: Mutex<Vec<(u32, bool, Arc<Cara>)>>,
}

impl Pesos {
    pub(super) fn del_catalogo(dir: &FsPath, nombre: &str) -> Self {
        let mut pesos = Self::default();
        if let Some(base) = dir.parent().filter(|_| !nombre.contains(['/', '\\', ':'])) {
            let vars = base.join("variables");
            pesos.registrar(false, vars.join(format!("{nombre}.ttf")), 0);
            pesos.registrar(true, vars.join(format!("{nombre}-Italic.ttf")), 0);
        }
        pesos
    }

    pub(super) fn registrar(&mut self, it: bool, ruta: PathBuf, indice: u32) {
        self.archivos[it as usize].get_or_insert((ruta, indice));
    }
}

impl Familia {
    fn variable(&self, it: bool) -> Option<&Variable> {
        let i = it as usize;
        self.pesos_finos.variables[i]
            .get_or_init(|| {
                let (datos, indice) = if let Some(b) = &self.crudos {
                    if it != self.pesos.is_empty() {
                        return None;
                    }
                    let sfnt = if b.starts_with(b"wOF2") {
                        wuff::decompress_woff2(b).ok()?
                    } else if b.starts_with(b"wOFF") {
                        wuff::decompress_woff1(b).ok()?
                    } else {
                        b.clone()
                    };
                    (sfnt, 0)
                } else {
                    let (ruta, n) = self.pesos_finos.archivos[i].as_ref()?;
                    (std::fs::read(ruta).ok()?, *n)
                };
                let datos = Arc::new(datos);
                let fuente: Arc<dyn AsRef<[u8]> + Send + Sync> = datos.clone();
                let font = Font::new(fuente, indice)?;
                let eje = font.axes().get_by_tag(Tag::new(b"wght"))?;
                let rango = (
                    f64::from(eje.min_value()).max(1.),
                    f64::from(eje.max_value()).min(1000.),
                );
                if rango.0 >= rango.1 || font.units_per_em() == 0 {
                    return None;
                }
                Some(Variable { font, datos, rango })
            })
            .as_ref()
    }

    /// Límites reales de wght para el estilo solicitado.
    pub fn rango_variable(&self, it: bool) -> Option<(f64, f64)> {
        Some(self.variable(it)?.rango)
    }

    /// Archivo variable para incrustarlo en una exportación editable. Excluye
    /// las carpetas privadas, las colecciones y los permisos insuficientes.
    pub fn datos_variable(&self, it: bool) -> Option<Arc<Vec<u8>>> {
        if !self.incrustable {
            return None;
        }
        let v = self.variable(it)?;
        let permisos = v.font.tables().os2().ok()?.fs_type();
        if v.datos.starts_with(b"ttcf") || permisos & (0x0002 | 0x0004 | 0x0200) != 0 {
            return None;
        }
        Some(v.datos.clone())
    }

    /// Una instancia por centésima de peso. Contornos y composición usan
    /// exactamente la misma ubicación normalizada de la fuente OpenType.
    pub fn cara_precisa(&self, peso: f64, it: bool) -> Option<Arc<Cara>> {
        if !peso.is_finite() {
            return None;
        }
        let variable = self.variable(it);
        let clave = (peso.clamp(1., 1000.) * 100.).round() as u32;
        let peso = f64::from(clave) / 100.;
        let mut recientes = self.pesos_finos.recientes.lock().unwrap();
        if let Some(i) = recientes
            .iter()
            .position(|&(k, cursiva, _)| k == clave && cursiva == it)
        {
            let item = recientes.remove(i);
            let cara = item.2.clone();
            recientes.push(item);
            return Some(cara);
        }
        let (base, nativo) = if let Some(v) = variable {
            let nativo = peso.clamp(v.rango.0, v.rango.1);
            let font = v
                .font
                .instance_builder()
                .variations([("wght", nativo as f32)])
                .build();
            let trozo = Trozo {
                rango: Vec::new(),
                upem: font.units_per_em() as f32,
                font,
                preciso: true,
                contornos: Mutex::default(),
            };
            (
                Arc::new(Cara::nueva(
                    &self.nombre,
                    nativo.round() as u16,
                    vec![trozo],
                )),
                nativo,
            )
        } else {
            // La comparación se hace antes de redondear, también en las
            // centésimas próximas al punto medio entre dos caras.
            let cursiva = (it && !self.pesos_it.is_empty()) || self.pesos.is_empty();
            let mut disponibles = if cursiva {
                self.pesos_it.clone()
            } else {
                self.pesos.clone()
            };
            disponibles.sort_by_key(|&p| (clave.abs_diff(u32::from(p) * 100), p));
            let base = disponibles
                .into_iter()
                .find_map(|p| self.cara_estilo(p, cursiva))
                .or_else(|| self.cara_cerca(peso.round() as u16, it))?;
            let nativo = f64::from(base.wt);
            (base, nativo)
        };
        // Al salir del eje variable se ajusta únicamente el exceso y se
        // conservan los avances de la instancia nativa del extremo.
        let radio = radio_sintetico(peso, nativo);
        let cara = if radio == 0. {
            base
        } else {
            Arc::new(Cara {
                trozos: base.trozos.clone(),
                ajuste: Some(Arc::new(Ajuste {
                    radio,
                    trazos: Mutex::default(),
                })),
                ..Cara::nueva(&base.fam, base.wt, vec![])
            })
        };
        if recientes.len() >= 12 {
            recientes.remove(0);
        }
        recientes.push((clave, it, cara.clone()));
        Some(cara)
    }
}

impl Cara {
    /// Radio firmado en em del ajuste sintético. Vale cero para una instancia nativa.
    pub fn ajuste_em(&self) -> f64 {
        self.ajuste.as_ref().map_or(0., |a| a.radio)
    }
}

pub(super) struct Ajuste {
    radio: f64,
    trazos: Mutex<HashMap<(u16, u32), Path>>,
}

impl Ajuste {
    /// Dilata o erosiona el relleno vectorial antes de escalarlo y situarlo en
    /// la línea. La anchura de avance de una cara estática permanece intacta.
    pub(super) fn glifo(&self, trozo: &Trozo, g: &Glifo) -> Path {
        let clave = (g.trozo, g.gid);
        if let Some(p) = self.trazos.lock().unwrap().get(&clave) {
            return p.clone();
        }
        let mut pb = PathBuilder::new();
        Cara::dibujar_ordenes(&mut pb, &trozo.contorno(g.gid), |x, y| (x, y));
        let base = pb.detach();
        let radio = (self.radio * f64::from(trozo.upem)) as f32;
        let path = Self::ajustar(base, radio);
        let mut trazos = self.trazos.lock().unwrap();
        if trazos.len() >= 512 {
            trazos.clear();
        }
        trazos.insert(clave, path.clone());
        path
    }

    fn ajustar(base: Path, radio: f32) -> Path {
        if base.is_empty() || radio == 0. {
            return base;
        }
        let mut tinta = Paint::default();
        tinta
            .set_style(PaintStyle::Stroke)
            .set_stroke_join(PaintJoin::Round);
        let operacion = if radio > 0. {
            PathOp::Union
        } else {
            PathOp::Difference
        };
        // En un trazo muy fino una erosión completa puede borrar el glifo.
        // Reducir el radio solo para ese glifo antes de volver al original.
        let mut ancho = 2. * radio.abs();
        let intentos = if radio < 0. { 7 } else { 1 };
        for _ in 0..intentos {
            let mut pb = PathBuilder::new();
            tinta.set_stroke_width(ancho);
            if path_utils::fill_path_with_paint(&base, &tinta, &mut pb, None, None) {
                let resultado = base
                    .op(&pb.detach(), operacion)
                    .and_then(|p| p.as_winding());
                if let Some(p) = resultado.filter(|p| !p.is_empty() && p.is_finite()) {
                    return p;
                }
            }
            // En curvas tangentes y contornos que se tocan, la unión booleana
            // puede fallar. Skia también puede construir el relleno y su
            // borde en una sola operación, sin cambiar el radio solicitado.
            if radio > 0. {
                tinta.set_style(PaintStyle::StrokeAndFill);
                let mut combinado = PathBuilder::new();
                if path_utils::fill_path_with_paint(&base, &tinta, &mut combinado, None, None) {
                    let p = combinado.detach();
                    if !p.is_empty() && p.is_finite() {
                        return p;
                    }
                }
            }
            ancho *= 0.5;
        }
        base
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::fuentes::Catalogo;

    fn recursos() -> PathBuf {
        FsPath::new(env!("CARGO_MANIFEST_DIR")).join("../app")
    }

    fn trazo(c: &Cara) -> Path {
        c.trazo("Águila 701 AV", 1000., 0., 0., 0.)
    }

    #[test]
    fn una_sola_cara_conserva_la_progresion_hasta_los_extremos() {
        for base in [1., 400., 700., 900., 1000.] {
            assert_eq!(radio_sintetico(base, base), 0.);
            let mut anterior = f32::NEG_INFINITY;
            for k in 100..=100_000 {
                let radio = radio_sintetico(k as f64 / 100., base);
                assert!((-0.020..0.045).contains(&radio));
                assert!(radio as f32 > anterior, "base {base}, centésimas {k}");
                anterior = radio as f32;
            }
        }
        let bytes = std::fs::read(recursos().join("fuentes/Inter-Regular.otf")).unwrap();
        let f = Familia::de_bytes("Solo", 400, false, &bytes).unwrap();
        let cara = |peso| f.cara_precisa(peso, false).unwrap();
        for (a, b) in [(1., 2.), (100., 101.), (900., 901.), (999., 1000.)] {
            assert_ne!(trazo(&cara(a)), trazo(&cara(b)), "{a} y {b}");
        }
    }

    #[test]
    fn la_erosion_extrema_conserva_el_trazo_fino() {
        let mut pb = PathBuilder::new();
        pb.move_to((0., 0.))
            .line_to((3., 0.))
            .line_to((3., 100.))
            .line_to((0., 100.))
            .close();
        let p = Ajuste::ajustar(pb.detach(), -10.);
        let ancho = p.compute_tight_bounds().width();
        assert!(ancho > 0. && ancho < 3.);
    }

    #[test]
    fn pesos_intermedios_en_la_misma_fuente_cambian_contornos_y_metricas() {
        let bytes = std::fs::read(recursos().join("variables/Inter.ttf")).unwrap();
        let f = Familia::de_bytes("Inter", 400, false, &bytes).unwrap();
        assert_eq!(f.rango_variable(false), Some((100., 900.)));
        assert_eq!(f.rango_variable(true), None);
        assert_eq!(
            f.datos_variable(false).unwrap().as_slice(),
            bytes.as_slice()
        );
        let nativa = f.cara(400).unwrap();
        let cara = |peso| f.cara_precisa(peso, false).unwrap();
        let pesos = [400., 402., 405., 405.25, 700., 701.];
        for par in pesos.windows(2) {
            let (a, b) = (cara(par[0]), cara(par[1]));
            assert_ne!(trazo(&a), trazo(&b), "pesos {par:?}");
            assert_eq!(b.ajuste_em(), 0.);
        }
        assert_ne!(
            cara(400.).ancho("AVATAR", 100., 0.),
            cara(700.).ancho("AVATAR", 100., 0.)
        );
        assert!(Arc::ptr_eq(&nativa, &f.cara_cerca(405, false).unwrap()));
        assert!(Arc::ptr_eq(&cara(405.25), &cara(405.254)));
        assert!(!Arc::ptr_eq(&cara(405.25), &cara(405.26)));
        assert!(cara(1.).ajuste_em() < 0. && cara(100.).ajuste_em() == 0.);
        assert!(cara(1000.).ajuste_em() > 0. && cara(900.).ajuste_em() == 0.);
        assert_ne!(trazo(&cara(1.)), trazo(&cara(100.)));
        assert_ne!(trazo(&cara(1000.)), trazo(&cara(900.)));
        assert!(Arc::ptr_eq(&cara(-1.), &cara(1.)));
        assert!(Arc::ptr_eq(&cara(1001.), &cara(1000.)));
        assert!(f.cara_precisa(f64::NAN, false).is_none());
        for p in 401..430 {
            let _ = cara(p as f64);
        }
        assert!(f.pesos_finos.recientes.lock().unwrap().len() <= 12);
    }

    #[test]
    fn pesos_estaticos_dilatan_y_erosionan_el_contorno_sin_mover_el_texto() {
        let bytes = std::fs::read(recursos().join("fuentes/Inter-Regular.otf")).unwrap();
        let f = Familia::de_bytes("Inter", 400, false, &bytes).unwrap();
        assert_eq!(f.rango_variable(false), None);
        let normal = f.cara(400).unwrap();
        assert!(Arc::ptr_eq(&normal, &f.cara_precisa(400., false).unwrap()));
        let fina = f.cara_precisa(395., false).unwrap();
        let gruesa = f.cara_precisa(405., false).unwrap();
        assert!(fina.ajuste_em() < 0. && gruesa.ajuste_em() > 0.);
        assert_eq!(gruesa.ajuste_em(), gruesa.escalada(0.7).ajuste_em());
        let ancho = |c: &Cara| {
            c.trazo("H", 1000., 0., 0., 0.)
                .compute_tight_bounds()
                .width()
        };
        assert!(ancho(&fina) < ancho(&normal) && ancho(&normal) < ancho(&gruesa));
        assert_eq!(normal.ancho("Hola", 48., 0.), gruesa.ancho("Hola", 48., 0.));
    }

    #[test]
    fn pesos_en_los_dos_estilos_del_catalogo_y_fuentes_privadas() {
        let dir = recursos();
        let manifest = std::fs::read(dir.join("variables/manifest.json")).unwrap();
        let manifest: serde_json::Value = serde_json::from_slice(&manifest).unwrap();
        let bytes = std::fs::read(dir.join("fuentes/Inter-Regular.otf")).unwrap();
        for familia in manifest["familias"].as_array().unwrap() {
            let nombre = familia["familia"].as_str().unwrap();
            let mut f = Familia::de_bytes(nombre, 400, false, &bytes).unwrap();
            f.crudos = None;
            f.pesos_finos = Pesos::del_catalogo(&dir.join("fuentes"), nombre);
            for archivo in familia["archivos"].as_array().unwrap() {
                let it = archivo["cursiva"].as_bool().unwrap();
                let eje = &archivo["ejes"]["wght"];
                let rango = (eje["min"].as_f64().unwrap(), eje["max"].as_f64().unwrap());
                assert_eq!(f.rango_variable(it), Some(rango), "{nombre}, cursiva {it}");
                assert!(f.datos_variable(it).is_some(), "{nombre}, cursiva {it}");
                let cara = |p| f.cara_precisa(p, it).unwrap();
                assert_ne!(
                    trazo(&cara(400.)),
                    trazo(&cara(402.)),
                    "{nombre}, cursiva {it}"
                );
                let alto = 701_f64.min(rango.1);
                if rango.1 == 700. {
                    let borde = cara(700.);
                    let extra = cara(701.);
                    assert_eq!(extra.wt, 700);
                    assert_eq!(borde.ajuste_em(), 0.);
                    assert!(extra.ajuste_em() > 0.);
                    assert_ne!(trazo(&borde), trazo(&extra), "{nombre}, cursiva {it}");
                    assert_eq!(borde.ancho("Arco", 30., 0.), extra.ancho("Arco", 30., 0.));
                }
                assert_ne!(
                    trazo(&cara(alto - 1.)),
                    trazo(&cara(alto)),
                    "{nombre}, cursiva {it}"
                );
            }
        }
        let locales = Catalogo::de_carpeta_privada(dir.join("variables"));
        let inter = locales.iter().find(|f| f.nombre == "Inter").unwrap();
        for it in [false, true] {
            assert!(inter.rango_variable(it).is_some());
            assert!(inter.datos_variable(it).is_none());
        }
    }
}
