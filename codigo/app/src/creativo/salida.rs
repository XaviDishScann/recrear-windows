//! Exportaciones derivadas de la escena actual. El proyecto y el historial
//! permanecen intactos aunque se cancele el diálogo o falle la verificación.
use super::{Escena, Foto, Taller, efectos::Modo, escena, pdf_vectorial};
use crate::psd_capas::{self, CapaPsd};
use lopdf::{Document, Object, Stream, dictionary};

const AVISO_FUSION: &str = "El PSD de Recrear admite capas en modo Normal. Para conservar las fusiones, se guardará una composición visible y debajo las capas originales rasterizadas y ocultas. El proyecto .recrear mantiene los ajustes editables.";
const AVISO_SVG: &str = "El SVG contiene las curvas, el texto convertido a trazados y los motivos visibles. Omite fotografías, papel, sombras, filtros y modos de fusión. Para la composición completa usa PNG o PDF.";

impl Taller {
    pub(super) fn exportar(&mut self, ext: &str) {
        let formato = if ext == "pdf-imagen" { "pdf" } else { ext };
        let aviso_vectorial = (ext == "pdf")
            .then(|| pdf_vectorial::aviso(&self.obra))
            .flatten();
        let aviso = match ext {
            "pdf" => aviso_vectorial.as_deref(),
            "svg" => Some(AVISO_SVG),
            "psd" if fusion(&self.obra) => Some(AVISO_FUSION),
            "psd" => Some(
                "Se guardarán capas de píxeles con sus efectos aplicados y opacidad de 8 bits, recortadas al lienzo. Las capas ocultas también se incluirán. Conserva el .recrear para seguir editando los objetos.",
            ),
            _ => None,
        };
        if let Some(texto) = aviso {
            let resultado = rfd::MessageDialog::new()
                .set_title(format!("Exportar {}", formato.to_uppercase()))
                .set_description(texto)
                .set_buttons(rfd::MessageButtons::OkCancel)
                .show();
            if !matches!(resultado, rfd::MessageDialogResult::Ok) {
                return;
            }
        }
        let Some(mut ruta) = rfd::FileDialog::new()
            .add_filter(formato.to_uppercase(), &[formato])
            .set_file_name(format!("Composición.{formato}"))
            .save_file()
        else {
            return;
        };
        if ruta.extension().is_none() {
            ruta.set_extension(formato);
        }
        if !ruta
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case(formato))
        {
            self.nota = format!("Selecciona un nombre que termine en .{formato}.");
            return;
        }
        self.nota = match self.producir(ext).and_then(|b| escena::escribir(&ruta, &b)) {
            Ok(()) => format!("Exportado · {}", ruta.display()),
            Err(e) => e,
        }
    }

    pub(crate) fn producir(&self, ext: &str) -> Result<Vec<u8>, String> {
        self.obra.validar()?;
        match ext {
            "png" => self.obra.png(self.exportacion),
            "svg" => self.obra.svg().map(String::into_bytes),
            "pdf" => pdf_vectorial::producir(&self.obra),
            "pdf-imagen" => pdf(self.obra.render(1.)?),
            "psd" => psd(&self.obra),
            _ => Err("Selecciona PNG, SVG, PDF o PSD.".into()),
        }
    }
}

// Un XObject RGB sin pérdidas y, si hace falta, una máscara de alfa recto.
// Los puntos de la página siguen el tamaño físico a 300 píxeles por pulgada.
fn pdf(foto: Foto) -> Result<Vec<u8>, String> {
    let mut doc = Document::with_version("1.5");
    let paginas = doc.new_object_id();
    let (w, h) = (foto.w as i64, foto.h as i64);
    let (ancho, alto) = (w as f32 * 72. / 300., h as f32 * 72. / 300.);
    let mut rgb = Vec::with_capacity(foto.w * foto.h * 3);
    for px in foto.rgba.chunks_exact(4) {
        rgb.extend_from_slice(&px[..3])
    }
    let mut imagen = dictionary! {
        "Type"=>"XObject","Subtype"=>"Image","Width"=>w,"Height"=>h,
        "ColorSpace"=>"DeviceRGB","BitsPerComponent"=>8,"Interpolate"=>false,
    };
    if foto.rgba.chunks_exact(4).any(|p| p[3] != 255) {
        let alfa = foto.rgba.chunks_exact(4).map(|p| p[3]).collect();
        let mascara = doc.add_object(Stream::new(
            dictionary! {
                "Type"=>"XObject","Subtype"=>"Image","Width"=>w,"Height"=>h,
                "ColorSpace"=>"DeviceGray","BitsPerComponent"=>8,
            },
            alfa,
        ));
        imagen.set("SMask", mascara);
    }
    drop(foto);
    let id = doc.add_object(Stream::new(imagen, rgb));
    let pintar = format!("q {ancho:.4} 0 0 {alto:.4} 0 0 cm /Lienzo Do Q");
    let contenido = doc.add_object(Stream::new(dictionary! {}, pintar.into_bytes()));
    let pagina = doc.add_object(dictionary! {
        "Type"=>"Page","Parent"=>paginas,"Contents"=>contenido,
        "Resources"=>dictionary!{"XObject"=>dictionary!{"Lienzo"=>id}},
        "MediaBox"=>vec![0.into(),0.into(),ancho.into(),alto.into()],
    });
    doc.objects.insert(
        paginas,
        Object::Dictionary(dictionary! {
            "Type"=>"Pages","Count"=>1,"Kids"=>vec![pagina.into()],
        }),
    );
    let raiz = doc.add_object(dictionary! {"Type"=>"Catalog","Pages"=>paginas});
    doc.trailer.set("Root", raiz);
    doc.compress();
    let mut b = Vec::new();
    doc.save_to(&mut b).map_err(|e| e.to_string())?;
    Ok(b)
}

pub(super) struct Plano<'a> {
    nombre: &'a str,
    pub(super) x: i32,
    pub(super) y: i32,
    pub(super) w: usize,
    pub(super) h: usize,
    pub(super) rgba: Vec<u8>,
    visible: bool,
    opacidad: u8,
}
impl<'a> Plano<'a> {
    pub(super) fn recortar(nombre: &'a str, f: Foto, visible: bool, opacidad: u8) -> Self {
        let (mut iz, mut ar, mut de, mut ab) = (f.w, f.h, 0, 0);
        for (y, fila) in f.rgba.chunks_exact(f.w * 4).enumerate() {
            let mut pix = fila.chunks_exact(4);
            if let Some(x) = pix.position(|p| p[3] > 0) {
                iz = iz.min(x);
                de = de.max(fila.chunks_exact(4).rposition(|p| p[3] > 0).unwrap_or(x) + 1);
                ar = ar.min(y);
                ab = y + 1;
            }
        }
        if ab == 0 {
            return Self {
                nombre,
                x: 0,
                y: 0,
                w: 1,
                h: 1,
                rgba: vec![0; 4],
                visible,
                opacidad,
            };
        }
        let (w, h) = (de - iz, ab - ar);
        let mut rgba = if w == f.w && h == f.h {
            f.rgba
        } else {
            let mut bytes = Vec::with_capacity(w * h * 4);
            for y in ar..ab {
                bytes.extend_from_slice(&f.rgba[(y * f.w + iz) * 4..(y * f.w + de) * 4]);
            }
            bytes
        };
        for px in rgba.chunks_exact_mut(4) {
            if px[3] == 0 {
                px[..3].fill(0)
            }
        }
        Self {
            nombre,
            x: iz as i32,
            y: ar as i32,
            w,
            h,
            rgba,
            visible,
            opacidad,
        }
    }
    fn canal(&self) -> CapaPsd<'_> {
        CapaPsd {
            nombre: self.nombre,
            x: self.x,
            y: self.y,
            w: self.w,
            h: self.h,
            rgba: &self.rgba,
            visible: self.visible,
            opacidad: self.opacidad,
        }
    }
}
fn fusion(s: &Escena) -> bool {
    s.capas.iter().any(|c| c.fx.modo != Modo::Normal)
}

fn psd(obra: &Escena) -> Result<Vec<u8>, String> {
    let (w, h) = (obra.w, obra.h);
    let combinar = fusion(obra);
    let fondo = !obra.transparente || obra.capas.is_empty();
    if obra.capas.len() + fondo as usize + combinar as usize > 64 {
        return Err(
            "El PSD admite hasta 64 capas contando el fondo y la composición de fusiones.".into(),
        );
    }
    let mut planos = Vec::new();
    let mut superficie = if combinar { w * h } else { 0 };
    if fondo {
        let mut papel = obra.clone();
        papel.capas.clear();
        let f = papel.render(1.)?;
        let p = Plano::recortar("Papel", f, !combinar, 255);
        superficie += p.w * p.h;
        planos.push(p);
    }
    for c in &obra.capas {
        let mut aislada = Escena::nueva(w, h);
        aislada.transparente = true;
        let mut copia = c.clone();
        // Una capa oculta o con opacidad cero conserva sus píxeles al activarla.
        copia.visible = true;
        copia.fx.opacidad = 1.;
        copia.fx.modo = Modo::Normal;
        aislada.capas.push(copia);
        let f = aislada.render(1.)?;
        let p = Plano::recortar(
            &c.nombre,
            f,
            c.visible && !combinar,
            (c.fx.opacidad * 255.).round() as u8,
        );
        superficie += p.w * p.h;
        if superficie > 64_000_000 {
            return Err("Las cajas de las capas superan 64 megapíxeles. Conserva el proyecto y exporta PNG o PDF.".into());
        }
        planos.push(p);
    }
    let mut compuesto = obra.render(1.)?;
    let mut capas: Vec<_> = planos.iter().map(Plano::canal).collect();
    if combinar {
        // Una sombra tenue puede redondear el alfa a cero. El PSD normaliza
        // esos píxeles a negro transparente tanto en la capa como en la vista.
        for px in compuesto.rgba.chunks_exact_mut(4) {
            if px[3] == 0 {
                px[..3].fill(0);
            }
        }
        capas.push(CapaPsd {
            nombre: "Composición con fusiones",
            x: 0,
            y: 0,
            w,
            h,
            rgba: &compuesto.rgba,
            visible: true,
            opacidad: 255,
        });
    }
    let b = psd_capas::codificar(w, h, &capas, &compuesto.rgba)?;
    let control = psd_capas::leer_propio(&b, w, h)?.ok_or("Faltan las capas del PSD.")?;
    if control.len() != capas.len()
        || control.iter().zip(&capas).any(|(a, b)| {
            (a.x, a.y, a.w, a.h, a.visible, a.opacidad)
                != (b.x, b.y, b.w, b.h, b.visible, b.opacidad)
                || (!b.nombre.trim().is_empty() && a.nombre != b.nombre)
                || a.rgba != b.rgba
        })
        || !vista_correcta(&b, &compuesto)
    {
        return Err("La verificación de la vista y las capas del PSD falló.".into());
    }
    Ok(b)
}

// El codificador escribe como último bloque los planos sin comprimir.
// En el compuesto del PSD, los canales semitransparentes van sobre blanco.
fn vista_correcta(b: &[u8], f: &Foto) -> bool {
    let canales = if f.rgba.chunks_exact(4).any(|p| p[3] != 255) {
        4
    } else {
        3
    };
    let tam = f.w * f.h;
    let Some(inicio) = b.len().checked_sub(tam * canales + 2) else {
        return false;
    };
    if b[inicio..inicio + 2] != [0, 0] {
        return false;
    }
    for (k, canal) in b[inicio + 2..].chunks_exact(tam).enumerate() {
        for (valor, p) in canal.iter().zip(f.rgba.chunks_exact(4)) {
            let esperado = match (k, p[3]) {
                (3, a) => a,
                (_, 0) => 0,
                (_, a) => {
                    ((u32::from(p[k]) * u32::from(a) + 255 * u32::from(255 - a) + 127) / 255) as u8
                }
            };
            if *valor != esperado {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn ejemplo() -> Taller {
        let mut t = Taller::abrir(None).unwrap();
        let mut obra = Escena::nueva(144, 96);
        obra.transparente = true;
        t.reemplazar(obra, None);
        t.decoracion(false);
        t.obra.capas[0].geo.giro = 8.375;
        t.obra.capas[0].fx.opacidad = 0.68;
        t.obra.capas[0].nombre = "Pétalos".into();
        t
    }

    #[test]
    fn png_escalado_svg_y_pdf_de_una_pagina_con_alfa() {
        let mut t = ejemplo();
        t.exportacion = 2.;
        let f = t.obra.render(1.).unwrap();
        let png = image::load_from_memory(&t.producir("png").unwrap())
            .unwrap()
            .into_rgba8();
        assert_eq!(png.dimensions(), (288, 192));
        assert_eq!(png.into_raw(), t.obra.render(2.).unwrap().rgba);
        let svg = String::from_utf8(t.producir("svg").unwrap()).unwrap();
        assert!(svg.contains("id=\"capa-1\""));
        assert!(!svg.contains("<image"));
        let b = t.producir("pdf-imagen").unwrap();
        let doc = Document::load_mem(&b).unwrap();
        assert_eq!(doc.get_pages().len(), 1);
        let rgb = doc
            .objects
            .values()
            .filter_map(|o| o.as_stream().ok())
            .find(|s| s.dict.has(b"SMask"))
            .unwrap();
        assert_eq!(rgb.dict.get(b"Width").unwrap().as_i64().unwrap(), 144);
        assert_eq!(rgb.dict.get(b"Height").unwrap().as_i64().unwrap(), 96);
        let alfa = rgb.dict.get(b"SMask").unwrap().as_reference().unwrap();
        let canal = doc
            .get_object(alfa)
            .unwrap()
            .as_stream()
            .unwrap()
            .get_plain_content()
            .unwrap();
        assert_eq!(
            canal,
            f.rgba.chunks_exact(4).map(|p| p[3]).collect::<Vec<_>>()
        );
        assert_eq!(
            rgb.get_plain_content().unwrap(),
            f.rgba
                .chunks_exact(4)
                .flat_map(|p| p[..3].iter().copied())
                .collect::<Vec<_>>()
        );
        assert!(t.producir("desconocido").is_err());
    }
    #[test]
    fn pdf_hibrido_conserva_curvas_foto_y_medidas() {
        let mut t = ejemplo();
        // Curva con geometría no trivial y opacidad distinta de 100%.
        let (w, h) = (t.obra.w, t.obra.h);
        t.obra.capas.push(super::super::Capa::nueva(
            "Foto",
            super::super::Contenido::Foto(std::sync::Arc::new(Foto {
                w: 2,
                h: 2,
                rgba: vec![
                    20, 80, 120, 255, 90, 0, 30, 160, 20, 30, 50, 100, 0, 30, 20, 0,
                ],
            })),
            20.,
            16.,
            w,
            h,
        ));
        let b = t.producir("pdf").unwrap();
        let doc = Document::load_mem(&b).unwrap();
        assert!(pdf_vectorial::comprobar_mixto(&doc).unwrap());
        let pagina = doc.get_dictionary(doc.get_pages()[&1]).unwrap();
        let caja = pagina.get(b"MediaBox").unwrap().as_array().unwrap();
        assert!((caja[2].as_float().unwrap() - 34.56).abs() < 0.001);
        assert!((caja[3].as_float().unwrap() - 23.04).abs() < 0.001);
        let fusion = &mut t.obra.capas[0];
        fusion.fx.modo = Modo::Suma;
        assert!(t.producir("pdf").is_err());
        assert!(t.producir("pdf-imagen").is_ok());
    }

    #[test]
    fn psd_mantiene_posiciones_y_capas_ocultas() {
        let mut t = ejemplo();
        t.decoracion(true);
        t.obra.capas[1].visible = false;
        let antes = t.obra.clone();
        let b = t.producir("psd").unwrap();
        let c = psd_capas::leer_propio(&b, 144, 96).unwrap().unwrap();
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].nombre, "Pétalos");
        assert!(c[0].x > 0 && c[0].w < 144);
        assert_eq!(c[0].opacidad, 173);
        assert!(!c[1].visible && c[1].rgba.iter().any(|&v| v > 0));
        assert_eq!(antes, t.obra);
        assert!(vista_correcta(&b, &t.obra.render(1.).unwrap()));
        let mut error = b;
        *error.last_mut().unwrap() ^= 1;
        assert!(!vista_correcta(&error, &t.obra.render(1.).unwrap()));
    }
    #[test]
    fn psd_preserva_la_apariencia_de_las_fusiones() {
        let mut t = ejemplo();
        t.obra.transparente = false;
        t.obra.capas[0].fx.modo = Modo::Multiplicar;
        t.obra.capas[0].fx.sombra.activa = true;
        let b = t.producir("psd").unwrap();
        let planos = psd_capas::leer_propio(&b, 144, 96).unwrap().unwrap();
        assert_eq!(planos.len(), 3);
        assert!(!planos[0].visible && !planos[1].visible && planos[2].visible);
        assert_eq!(planos[2].rgba, t.obra.render(1.).unwrap().rgba);
        t.obra.transparente = true;
        t.obra.capas[0].fx.sombra.color = [120, 55, 50];
        let transparente = t.producir("psd").unwrap();
        assert!(vista_correcta(&transparente, &t.obra.render(1.).unwrap()));
    }
}
