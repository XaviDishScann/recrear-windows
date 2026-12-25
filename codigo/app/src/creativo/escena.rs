use super::{adorno::Adorno, efectos::Efectos, geometria::Geometria, trazo::Trazo};
use crate::trabajo;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use resvg::{tiny_skia, usvg};
use serde::{Deserialize, Serialize};
use std::{io::Write, path::Path, sync::Arc};

const PIX: usize = 24_000_000;
const MAX_PROYECTO: u64 = 256 * 1024 * 1024;
pub(super) fn revisar(w: usize, h: usize) -> Result<(), String> {
    if w == 0 || h == 0 || w > 24000 || h > 24000 || w.saturating_mul(h) > PIX {
        return Err("El tamaño máximo es de 24 megapíxeles y 24.000 píxeles por lado.".into());
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Foto {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
}
impl Serialize for Foto {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let bytes =
            trabajo::png_rgba(self.w, self.h, &self.rgba).map_err(serde::ser::Error::custom)?;
        s.serialize_str(&STANDARD.encode(bytes))
    }
}
impl<'de> Deserialize<'de> for Foto {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let texto = String::deserialize(d)?;
        let b = STANDARD.decode(texto.as_bytes()).map_err(Error::custom)?;
        if b.len() < 24 || !b.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Err(Error::custom("Imagen de capa dañada"));
        }
        let w = u32::from_be_bytes(b[16..20].try_into().unwrap()) as usize;
        let h = u32::from_be_bytes(b[20..24].try_into().unwrap()) as usize;
        revisar(w, h).map_err(Error::custom)?;
        let im = image::load_from_memory_with_format(&b, image::ImageFormat::Png)
            .map_err(Error::custom)?
            .into_rgba8();
        if im.dimensions() != (w as u32, h as u32) {
            return Err(Error::custom("Tamaño de capa incorrecto"));
        }
        Ok(Self {
            w,
            h,
            rgba: im.into_raw(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Contenido {
    Foto(Arc<Foto>),
    Adorno(Adorno),
    Curva(super::curva::Curva),
    Pluma(Trazo),
    Vector(Arc<String>),
    Texto(super::texto::Texto),
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Capa {
    pub nombre: String,
    #[serde(default)]
    pub es_base: bool,
    pub visible: bool,
    pub fija: bool,
    pub geo: Geometria,
    pub fx: Efectos,
    #[serde(default)]
    pub pincel: super::pincel::Pincel,
    pub arte: Contenido,
}

fn leer_svg(xml: &str) -> Result<usvg::Tree, String> {
    if xml.len() > 16 * 1024 * 1024 {
        return Err("SVG demasiado grande".into());
    }
    let arbol = roxmltree::Document::parse(xml).map_err(|e| e.to_string())?;
    if arbol.root_element().tag_name().name() != "svg" {
        return Err("Se esperaba una raíz SVG".into());
    }
    for e in arbol.descendants().filter(|n| n.is_element()) {
        if !matches!(
            e.tag_name().name(),
            "svg"
                | "g"
                | "path"
                | "rect"
                | "line"
                | "circle"
                | "ellipse"
                | "polygon"
                | "polyline"
                | "title"
                | "desc"
                | "defs"
                | "linearGradient"
                | "radialGradient"
                | "stop"
                | "clipPath"
        ) {
            return Err("Importa un SVG de formas y curvas. Convierte el texto a curvas y quita imágenes o filtros.".into());
        }
        if e.attributes()
            .any(|a| a.name() == "href" || a.name().starts_with("on"))
        {
            return Err("SVG con enlaces o eventos externos".into());
        }
    }
    usvg::Tree::from_str(xml, &usvg::Options::default(), &usvg::Resolvers::default())
        .map_err(|e| e.to_string())
}

impl Capa {
    pub fn nueva(nombre: &str, arte: Contenido, w: f32, h: f32, lw: usize, lh: usize) -> Self {
        Self {
            nombre: nombre.to_owned(),
            es_base: false,
            visible: true,
            fija: false,
            geo: Geometria::nueva(lw as f32 * 0.5, lh as f32 * 0.5, w, h),
            fx: Efectos::default(),
            pincel: Default::default(),
            arte,
        }
    }
    pub fn foto(d: &trabajo::Documento) -> Result<Self, String> {
        let (w, h) = (d.im.w, d.im.h);
        revisar(w, h)?;
        let rgba = if let Some(premul) = &d.im.premul {
            let mut pixels = premul.clone();
            for c in pixels.chunks_exact_mut(4) {
                let a = c[3] as u32;
                for k in &mut c[..3] {
                    *k = if a == 0 {
                        0
                    } else {
                        ((u32::from(*k) * 255 + a / 2) / a).min(255) as u8
                    };
                }
            }
            pixels
        } else {
            d.im.rgba.clone()
        };
        Ok(Self::nueva(
            &d.nombre,
            Contenido::Foto(Arc::new(Foto { w, h, rgba })),
            w as f32,
            h as f32,
            w,
            h,
        ))
    }
    pub fn importar(ruta: &Path) -> Result<Self, String> {
        if ruta
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("svg"))
        {
            if ruta.metadata().map_err(|e| e.to_string())?.len() > 16 * 1024 * 1024 {
                return Err("SVG demasiado grande".into());
            }
            let xml = std::fs::read_to_string(ruta).map_err(|e| e.to_string())?;
            let arbol = leer_svg(&xml)?;
            let (w, h) = (arbol.size().width(), arbol.size().height());
            let escala = 1f32.min(4000. / w.max(h));
            let (w, h) = ((w * escala).max(1.), (h * escala).max(1.));
            let s = arbol.to_string(&usvg::WriteOptions::default());
            leer_svg(&s)?;
            let nombre = ruta.file_name().unwrap_or_default().to_string_lossy();
            Ok(Self::nueva(
                &nombre,
                Contenido::Vector(Arc::new(s)),
                w,
                h,
                w.ceil() as usize,
                h.ceil() as usize,
            ))
        } else {
            Self::foto(&trabajo::abrir(ruta)?)
        }
    }
    pub(super) fn cuerpo(&self, prefijo: Option<String>) -> String {
        match &self.arte {
            Contenido::Texto(t) => t.svg(),
            Contenido::Curva(p) => p.svg(self.geo.ancho, self.geo.alto),
            Contenido::Adorno(a) => a.svg(self.geo.ancho, self.geo.alto),
            Contenido::Pluma(t) => t.svg(),
            Contenido::Vector(s) => {
                let Ok(t) = leer_svg(s) else {
                    return String::new();
                };
                let s = t.to_string(&usvg::WriteOptions {
                    id_prefix: prefijo,
                    ..Default::default()
                });
                format!(
                    r#"<g transform="scale({} {})">{s}</g>"#,
                    self.geo.ancho / t.size().width(),
                    self.geo.alto / t.size().height()
                )
            }
            Contenido::Foto(_) => String::new(),
        }
    }
    pub(super) fn fuente(&self, z: f32) -> Result<Arc<Foto>, String> {
        if let Contenido::Foto(f) = &self.arte {
            return Ok(f.clone());
        }
        let (a, b) = (self.geo.ancho, self.geo.alto);
        let k = (z * self.geo.escala)
            .min((PIX as f32 / (a * b)).sqrt())
            .min(24000. / a.max(b));
        let (w, h) = (
            (a * k).round().max(1.) as u32,
            (b * k).round().max(1.) as u32,
        );
        let xml = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{a}" height="{b}" viewBox="0 0 {a} {b}">{}</svg>"#,
            self.cuerpo(None)
        );
        let arbol =
            usvg::Tree::from_str(&xml, &usvg::Options::default(), &usvg::Resolvers::default())
                .map_err(|e| e.to_string())?;
        let mut pm =
            tiny_skia::Pixmap::new(w, h).ok_or("No se pudo reservar la superficie vectorial")?;
        resvg::render(
            &arbol,
            tiny_skia::Transform::from_scale(w as f32 / a, h as f32 / b),
            &mut pm.as_mut(),
        );
        let mut rgba = pm.take();
        for px in rgba.chunks_exact_mut(4) {
            let a = u32::from(px[3]);
            if a > 0 && a < 255 {
                for c in &mut px[..3] {
                    *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
        Ok(Arc::new(Foto {
            w: w as usize,
            h: h as usize,
            rgba,
        }))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Escena {
    version: u8,
    pub w: usize,
    pub h: usize,
    pub papel: [u8; 3],
    pub transparente: bool,
    pub capas: Vec<Capa>,
}

impl Escena {
    pub fn nueva(w: usize, h: usize) -> Self {
        Self {
            version: 1,
            w,
            h,
            papel: [253, 248, 236],
            transparente: false,
            capas: vec![],
        }
    }
    pub fn ejemplo() -> Self {
        let mut s = Self::nueva(1600, 1600);
        s.capas.push(Capa::nueva(
            "Roseta",
            Contenido::Adorno(Adorno::default()),
            1400.,
            1400.,
            s.w,
            s.h,
        ));
        s
    }
    pub fn desde(c: Capa) -> Self {
        let mut s = Self::nueva(c.geo.ancho.ceil() as usize, c.geo.alto.ceil() as usize);
        s.transparente = true;
        s.capas.push(c);
        s
    }
    pub fn validar(&self) -> Result<(), String> {
        revisar(self.w, self.h)?;
        if self.version != 1 || self.capas.len() > 64 {
            return Err("Versión incompatible o más de 64 capas".into());
        }
        let mut total = 0;
        for c in &self.capas {
            if c.nombre.len() > 2048 || !c.geo.validar() || !c.fx.validar() || !c.pincel.validar() {
                return Err(format!("Parámetros no válidos en {}", c.nombre));
            }
            match &c.arte {
                Contenido::Curva(p) => p.validar(c.geo.ancho, c.geo.alto)?,
                Contenido::Texto(t) if !t.validar() => {
                    return Err("El texto o sus curvas no son válidos.".into());
                }
                Contenido::Adorno(a) if !a.validar() => {
                    return Err("Ornamento fuera de rango".into());
                }
                Contenido::Pluma(t) if !t.validar() => return Err("Comprueba los nodos".into()),
                Contenido::Vector(s) => {
                    leer_svg(s)?;
                }
                Contenido::Foto(im) => {
                    revisar(im.w, im.h)?;
                    if im.rgba.len() != im.w * im.h * 4 {
                        return Err("Tamaño de foto no válido".into());
                    }
                    total += im.w * im.h;
                }
                _ => (),
            }
        }
        if total > 96_000_000 {
            return Err("El proyecto admite en total 96 megapíxeles en fotos".into());
        }
        Ok(())
    }
    pub fn abrir(ruta: &Path) -> Result<Self, String> {
        if ruta.metadata().map_err(|e| e.to_string())?.len() > MAX_PROYECTO {
            return Err("El proyecto supera 256 MiB".into());
        }
        let data = std::fs::read(ruta).map_err(|e| e.to_string())?;
        let s: Self = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
        s.validar()?;
        Ok(s)
    }
    pub fn guardar(&self, ruta: &Path) -> Result<(), String> {
        self.validar()?;
        let b = serde_json::to_vec(self).map_err(|e| e.to_string())?;
        if b.len() as u64 > MAX_PROYECTO {
            return Err("El proyecto supera 256 MiB".into());
        }
        let vuelta: Self = serde_json::from_slice(&b).map_err(|e| e.to_string())?;
        if &vuelta != self {
            return Err("El proyecto no superó la verificación".into());
        }
        escribir(ruta, &b)
    }
    pub fn render(&self, z: f32) -> Result<Foto, String> {
        let w = ((self.w as f32 * z).round() as usize).max(1);
        let h = ((self.h as f32 * z).round() as usize).max(1);
        revisar(w, h)?;
        if !(0.00001..=64.).contains(&z) {
            return Err("Escala no válida".into());
        }
        let mut rgba = vec![0u8; w * h * 4];
        if !self.transparente {
            let p = [self.papel[0], self.papel[1], self.papel[2], 255];
            for c in rgba.chunks_exact_mut(4) {
                c.copy_from_slice(&p);
            }
        }
        let mut buf = vec![0; w * h * 4];
        for c in self
            .capas
            .iter()
            .filter(|c| c.visible && c.fx.opacidad > 0.)
        {
            if !c.geo.validar() || !c.fx.validar() {
                return Err("Ajuste fuera de rango".into());
            }
            let src = c.fuente(z)?;
            c.geo.pintar(&src.rgba, src.w, src.h, &mut buf, w, h, z);
            c.fx.aplicar(&mut buf, w, h, z);
            c.pincel.aplicar(&mut buf, w, h, &c.geo, z);
            c.fx.componer(&mut rgba, &buf, w, h, z);
        }
        Ok(Foto { w, h, rgba })
    }
    pub fn png(&self, z: f32) -> Result<Vec<u8>, String> {
        let f = self.render(z)?;
        trabajo::png_rgba(f.w, f.h, &f.rgba)
    }
    pub fn svg(&self) -> Result<String, String> {
        let mut s = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{}" height="{}" viewBox="0 0 {} {}">"#,
            self.w, self.h, self.w, self.h
        );
        let mut n = 0;
        for (i, c) in self.capas.iter().enumerate().filter(|(_, c)| c.visible) {
            let mut cuerpo = c.cuerpo(Some(format!("v{i}-")));
            if cuerpo.is_empty() {
                continue;
            }
            if matches!(
                c.arte,
                Contenido::Pluma(_) | Contenido::Texto(_) | Contenido::Curva(_)
            ) {
                cuerpo = format!(
                    r#"<defs><clipPath id="limite-{i}"><rect width="{}" height="{}"/></clipPath></defs><g clip-path="url(#limite-{i})">{cuerpo}</g>"#,
                    c.geo.ancho, c.geo.alto
                );
            }
            let matriz = c
                .geo
                .matriz_svg()
                .ok_or("SVG admite giro y escala. Para conservar la perspectiva exporta PNG.")?;
            s.push_str(&format!(
                r#"<g id="capa-{}" transform="{}" opacity="{}">{}</g>"#,
                i + 1,
                matriz,
                c.fx.opacidad,
                cuerpo
            ));
            n += 1;
        }
        if n == 0 {
            return Err("No hay trazados visibles. Añade una figura o dibuja con la pluma.".into());
        }
        s.push_str("</svg>");
        leer_svg(&s)?;
        Ok(s)
    }
}

pub fn escribir(ruta: &Path, b: &[u8]) -> Result<(), String> {
    let carpeta = ruta.parent().ok_or("Falta la ruta de salida")?;
    let tmp = carpeta.join(format!(
        ".creativo-{}-{}.tmp",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    let mut f = std::fs::File::create_new(&tmp).map_err(|e| e.to_string())?;
    let r = f.write_all(b).and_then(|_| f.sync_all());
    drop(f);
    let r = r.and_then(|_| std::fs::rename(&tmp, ruta));
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r.map_err(|e| e.to_string())
}
