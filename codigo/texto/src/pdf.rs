//! Un PDF hecho por ordenador, nativo y en Rust puro (hayro): la página dibujada como Original y su capa de texto
//! exacta (cada letra con su texto, su fuente, su cuerpo y su sitio). Es lo que la app web saca de pdf.js
//! (getTextContent + pdftRuns + pdftVisible): aquí se lee el contenido de la página con hayro-syntax y cada
//! fuente con hayro-font, sin navegador. Las fuentes estándar sin incrustar se dibujan con las de Foxit que trae
//! hayro (las mismas medidas que Helvetica, Times y Courier), así que la página sale igual en cualquier PC.
use hayro::hayro_interpret::kurbo::{Affine, Point};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::content::ops::TypedInstruction;
use hayro::hayro_syntax::object::{Array, Dict, Name, Object, Stream};
use hayro::hayro_syntax::page::{Page, Resources};
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::vello_cpu::{Pixmap, RasterizerSettings, RenderContext, Resources as RecursosVello, TargetInit};
use hayro::{RenderCache, RenderSettings};
use hayro_font::{CharCode, Font, FontCache, FontGlyph};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use crate::fuentes::Catalogo;
use hayro::hayro_interpret::font::{FontQuery, StandardFont};
mod declaradas;
pub use declaradas::fuentes_declaradas;

/// Cómo se dibujan las fuentes que el PDF no trae: con la libre de sus mismas medidas que usa el texto editable
/// (Helvetica y Arial → Arimo, Times → Tinos, Courier → Cousine, y las demás por su nombre o su estilo). Así el
/// Original y lo que se escribe después son la misma letra, y una página sale igual en cualquier PC. Sin ella en el
/// catálogo, las de Foxit que trae hayro.
pub fn ajustes(cat: &Catalogo) -> InterpreterSettings {
    let fams: Vec<Arc<crate::fuentes::Familia>> = cat.familias.clone();
    let cache: Arc<Mutex<HashMap<(String, u16, bool), Option<hayro_font::FontData>>>> = Arc::new(Mutex::new(HashMap::new()));
    let pick = move |names: &[&str], wt: u16, it: bool| -> Option<(hayro_font::FontData, u32)> {
        for n in names { let Some(f) = fams.iter().find(|f| f.nombre == *n) else { continue };
            let k = (n.to_string(), wt, it);
            let d = cache.lock().unwrap().entry(k).or_insert_with(|| f.sfnt_latin(wt, it).map(|b| Arc::new(b) as hayro_font::FontData)).clone();
            if let Some(d) = d { return Some((d, 0)); } }
        None
    };
    let def = InterpreterSettings::default();
    InterpreterSettings { font_resolver: Arc::new(move |q| match q {
        FontQuery::Standard(s) => {
            use StandardFont::*;
            let r = match s { Helvetica => Some((["Arimo"], 400, false)), HelveticaBold => Some((["Arimo"], 700, false)), HelveticaOblique => Some((["Arimo"], 400, true)), HelveticaBoldOblique => Some((["Arimo"], 700, true)),
                TimesRoman => Some((["Tinos"], 400, false)), TimesBold => Some((["Tinos"], 700, false)), TimesItalic => Some((["Tinos"], 400, true)), TimesBoldItalic => Some((["Tinos"], 700, true)),
                Courier => Some((["Cousine"], 400, false)), CourierBold => Some((["Cousine"], 700, false)), CourierOblique => Some((["Cousine"], 400, true)), CourierBoldOblique => Some((["Cousine"], 700, true)), _ => None };
            r.and_then(|(n, w, i)| pick(&n, w, i)).or_else(|| Some(s.get_font_data()))
        }
        FontQuery::Fallback(f) => {
            if f.character_collection.is_some() { return Some(f.pick_standard_font().get_font_data()); }
            let raw = format!("{} {}", f.post_script_name.clone().unwrap_or_default(), f.font_name.clone().unwrap_or_default());
            let names = crate::pdf_doc::sustitutas(&raw).unwrap_or_else(|| if f.is_fixed_pitch { crate::pdf_doc::pool("mono") } else if f.is_serif { crate::pdf_doc::pool("serif") } else { crate::pdf_doc::pool(&raw) });
            let nm = crate::pdf_doc::nombre_pdf(f.post_script_name.as_deref().unwrap_or(""));
            let wt = if f.is_bold { nm.wt.max(700) } else if f.font_weight != 400 { f.font_weight as u16 } else { nm.wt };
            pick(&names, wt, f.is_italic || nm.it).or_else(|| Some(f.pick_standard_font().get_font_data()))
        }
    }), ..def }
}

/// Una fuente del PDF: su nombre PostScript tal cual (con el prefijo de subconjunto) y, si viene incrustada en un
/// formato que se puede componer (TrueType u OpenType), sus bytes.
#[derive(Clone, Debug, Default)]
pub struct FuentePdf { pub nombre: String, pub subtipo: String, pub datos: Option<Vec<u8>>, pub incrustada: bool, pub type3: bool, pub vertical: bool,
    /// cada carácter con su letra de la fuente incrustada (para rehacer su mapa de caracteres, como pdf.js)
    pub mapa: Vec<(u32, u32)> }

/// Un trozo de texto dentro de un tramo: su origen a lo largo de la línea (u, px), su texto y su ancho (px).
#[derive(Clone, Debug)]
pub struct Item { pub u: f64, pub s: String, pub w: f64 }

/// Un tramo: texto seguido con la misma fuente, cuerpo y giro (pdftRuns), en píxeles del Original.
#[derive(Clone, Debug)]
pub struct Tramo { pub x: f64, pub y: f64, pub size: f64, pub ang: f64, pub hs: f64, pub font: String, pub text: String, pub w: f64, pub items: Vec<Item> }

/// La capa de texto de una página: los tramos, las fuentes por clave y cuántas letras se dibujan (vis) o no (inv).
#[derive(Clone, Debug, Default)]
pub struct TextoPag { pub tramos: Vec<Tramo>, pub fuentes: HashMap<String, FuentePdf>, pub vis: usize, pub inv: usize }

/// Abre un PDF (con contraseña vacía, como pdf.js).
pub fn abrir(bytes: Vec<u8>) -> Option<Pdf> { Pdf::new(bytes).ok() }
pub fn n_paginas(pdf: &Pdf) -> usize { pdf.pages().len() }

/// Conserva la parte entera del tamaño físico, sin perder una fila o una
/// columna cuando un número entero de píxeles cae justo debajo en f32.
/// Una página de 45 puntos a 200 ppp debe medir 125 px en vez de 124.
fn lado_pdf(puntos: f32, escala: f64) -> Option<u16> {
    let px = puntos as f64 * escala;
    if !px.is_finite() || px <= 0.0 || px > u16::MAX as f64 {
        return None;
    }
    // Un solo ULP en el producto de dimensiones no debe truncar un entero.
    Some(px.next_up().floor().max(1.0) as u16)
}

/// La página `i` dibujada a `escala` (ppp / 72), sobre blanco, en RGBA sin premultiplicar.
pub fn dibujar(pdf: &Pdf, i: usize, escala: f64, cat: &Catalogo) -> Option<(usize, usize, Vec<u8>)> {
    dibujar_muestreado(pdf, i, escala, cat, 1)
}

/// Lienzo intermedio con bloques completos de muestras. Se calcula primero el
/// tamaño final para no perder la última fila ni añadir fracciones de bloque.
pub fn dibujar_muestreado(pdf: &Pdf, i: usize, escala: f64, cat: &Catalogo, factor: u8) -> Option<(usize, usize, Vec<u8>)> {
    if !matches!(factor, 1 | 2 | 4 | 8) { return None; }
    let page = pdf.pages().get(i)?;
    let (pw, ph) = page.render_dimensions();
    let w = lado_pdf(pw, escala)?.checked_mul(factor.into())?;
    let h = lado_pdf(ph, escala)?.checked_mul(factor.into())?;
    if factor > 1 && usize::from(w) * usize::from(h) > 16_000_000 { return None; }
    // El lienzo tiene tamaño propio. La misma transformación de Hayro conserva
    // las posiciones de dibujo y evita estirar la página al recuperar el borde.
    let mut ctx = RenderContext::new(w, h);
    let transform = Affine::scale(escala as f32 as f64 * f64::from(factor)) * page.initial_transform(true).to_kurbo_affine();
    let ajustes_render = RenderSettings { hinting: false, glyph_caching: false, ..RenderSettings::default() };
    hayro::render_into(page, &RenderCache::new(), &ajustes(cat), &ajustes_render, &mut ctx, transform);
    ctx.flush();
    let mut px = Pixmap::new(w, h);
    ctx.render_with(&mut px, &mut RecursosVello::default(), RasterizerSettings {
        target_init: TargetInit::Clear(WHITE),
        ..Default::default()
    });
    let rgba = px.take_rgba8(hayro::vello_cpu::peniko::ImageAlphaType::Alpha);
    Some((w as usize, h as usize, rgba))
}

#[derive(Clone)]
struct Ts<'a> { tc: f64, tw: f64, th: f64, tl: f64, fs: f64, rise: f64, mode: i64, font: Option<(String, Font<'a>)> }

/// Un trozo de texto tal como lo daría pdf.js: transformada (en px), ancho (px), texto y fuente.
struct Crudo { m: Affine, w: f64, s: String, font: String, eol: bool }

struct Lector<'a> {
    cache: FontCache<'a>, set: InterpreterSettings, vp: Affine,
    fuentes: HashMap<String, FuentePdf>, items: Vec<Crudo>, vis: usize, inv: usize,
    // el trozo en curso: su transformada al empezar, el punto final (px) y el texto
    cur: Option<(Affine, Point, String, String, f64)>,
}

fn uni(font: &Font<'_>, gid: hayro_font::GlyphId, code: CharCode) -> Option<String> {
    let u = match font.glyph(gid, code) { FontGlyph::Outline(g) => g.as_unicode(), FontGlyph::Type3(g) => g.as_unicode() };
    let mut t = match u? { hayro::hayro_interpret::hayro_cmap::BfString::Char(c) => c.to_string(), hayro::hayro_interpret::hayro_cmap::BfString::String(s) => s };
    t.retain(|c| c != '\u{0}'); Some(t)
}
fn nombre_obj(o: &Name<'_>) -> String { o.as_str().to_string() }

fn bytes_fuente(dict: &Dict<'_>) -> (Option<Vec<u8>>, bool) {
    // la descripción de la fuente: la suya, o la de su descendiente (Type0)
    let desc = dict.get::<Dict<'_>>(b"FontDescriptor".as_slice()).or_else(|| {
        dict.get::<Array<'_>>(b"DescendantFonts".as_slice()).and_then(|a| a.iter::<Dict<'_>>().next()).and_then(|d| d.get::<Dict<'_>>(b"FontDescriptor".as_slice()))
    });
    let Some(desc) = desc else { return (None, false) };
    if let Some(s) = desc.get::<Stream<'_>>(b"FontFile2".as_slice()) { return (s.decoded().ok().map(|c| c.into_owned()), true); }
    if let Some(s) = desc.get::<Stream<'_>>(b"FontFile3".as_slice()) {
        let otf = s.dict().get::<Name<'_>>(b"Subtype".as_slice()).map(|n| n.as_str() == "OpenType").unwrap_or(false);
        return (if otf { s.decoded().ok().map(|c| c.into_owned()) } else { None }, true);
    }
    if desc.get::<Stream<'_>>(b"FontFile".as_slice()).is_some() { return (None, true); }
    (None, false)
}

impl<'a> Lector<'a> {
    fn fuente(&mut self, res: &Resources<'a>, name: &Name<'_>, form: &str) -> Option<(String, Font<'a>)> {
        let dict = res.get_font(name)?;
        let key = match res.fonts.get_ref(name.as_ref()) { Some(r) => format!("{r:?}"), None => format!("{form}/{}", nombre_obj(name)) };
        if !self.fuentes.contains_key(&key) {
            let base = dict.get::<Name<'_>>(b"BaseFont".as_slice()).map(|n| n.as_str().to_string()).unwrap_or_default();
            let sub = dict.get::<Name<'_>>(b"Subtype".as_slice()).map(|n| n.as_str().to_string()).unwrap_or_default();
            let (datos, incr) = bytes_fuente(&dict);
            let enc = dict.get::<Name<'_>>(b"Encoding".as_slice()).map(|n| n.as_str().to_string()).unwrap_or_default();
            let simple = sub != "Type0" && datos.is_some();
            self.fuentes.insert(key.clone(), FuentePdf { nombre: if base.is_empty() { nombre_obj(name) } else { base }, type3: sub == "Type3", subtipo: sub, datos, incrustada: incr, vertical: enc.ends_with("-V"), mapa: vec![] });
            if simple { if let Some(f) = self.cache.font(&dict, &self.set.font_resolver, &self.set.cmap_resolver) {
                let mut m = vec![];
                for v in 0..=255u32 { let code = CharCode { value: v, len: 1 }; let gid = f.map_code(code); if gid.to_u32() == 0 { continue; }
                    if let Some(c) = uni(&f, gid, code).and_then(|t| { let mut it = t.chars(); let c = it.next()?; it.next().is_none().then_some(c) }) { m.push((c as u32, gid.to_u32())); } }
                self.fuentes.get_mut(&key).unwrap().mapa = m;
            } }
        }
        let f = self.cache.font(&dict, &self.set.font_resolver, &self.set.cmap_resolver)?;
        Some((key, f))
    }

    fn cerrar(&mut self, eol: bool) {
        if let Some((m, end, s, font, _)) = self.cur.take() {
            let size = (m.as_coeffs()[2].powi(2) + m.as_coeffs()[3].powi(2)).sqrt();
            let [a, b, ..] = m.as_coeffs(); let ang = b.atan2(a);
            let o = m * Point::ORIGIN; let w = (end.x - o.x) * ang.cos() + (end.y - o.y) * ang.sin();
            if size > 0.0 { self.items.push(Crudo { m, w, s, font, eol }); }
        }
    }

    /// Una cadena mostrada (Tj, ', ", o una de TJ): letra a letra, con sus avances y los espacios de PDF.
    fn mostrar(&mut self, ctm: Affine, tm: &mut Affine, ts: &Ts<'a>, bytes: &[u8]) {
        let Some((key, font)) = ts.font.clone() else { return };
        if !font.is_horizontal() || self.fuentes.get(&key).map_or(false, |f| f.vertical) { self.cerrar(true); return; }
        let mut i = 0;
        while i < bytes.len() {
            let code: CharCode = font.read_code(bytes, i); i += (code.len as usize).max(1);
            let trm = ctm * *tm * Affine::new([ts.fs * ts.th, 0.0, 0.0, ts.fs, 0.0, ts.rise]);
            let full = self.vp * trm;
            let gid = font.map_code(code);
            let txt = uni(&font, gid, code).unwrap_or_default();
            if gid.to_u32() != 0 { let mut cs = txt.chars(); if let (Some(c), None) = (cs.next(), cs.next()) { if let Some(fp) = self.fuentes.get_mut(&key).filter(|f| f.datos.is_some()) { fp.mapa.push((c as u32, gid.to_u32())); } } }
            if ts.mode & 3 == 3 { self.inv += 1; } else { self.vis += 1; }
            let adv = font.code_advance(code).x / 1000.0;
            let ws = if code.value == 32 && code.len == 1 { ts.tw } else { 0.0 };
            let tx = (adv * ts.fs + ts.tc + ws) * ts.th;
            let o = full * Point::ORIGIN;
            let sz = (full.as_coeffs()[2].powi(2) + full.as_coeffs()[3].powi(2)).sqrt();
            // ¿sigue el trozo en curso? Misma fuente y cuerpo, misma línea y un hueco razonable (como pdf.js)
            let mut nuevo = true; let mut linea = true;
            if let Some((m0, end, s, f0, s0)) = &mut self.cur {
                let [a, b, ..] = m0.as_coeffs(); let ang = b.atan2(a); let (c, sn) = (ang.cos(), ang.sin());
                let [fa, fb, ..] = full.as_coeffs(); let ang1 = fb.atan2(fa);
                let gap = c * (o.x - end.x) + sn * (o.y - end.y); let dv = -sn * (o.x - end.x) + c * (o.y - end.y);
                linea = dv.abs() >= 0.2 * *s0;
                if *f0 == key && (sz - *s0).abs() <= 0.02 * *s0 && (ang1 - ang).abs() < 0.01 && dv.abs() < 0.2 * *s0 && gap > -0.5 * *s0 && gap < 1.5 * *s0 {
                    nuevo = false;
                    if gap > 0.102 * *s0 && !s.ends_with(char::is_whitespace) && !txt.starts_with(char::is_whitespace) { s.push(' '); }
                    s.push_str(&txt);
                }
            }
            if nuevo { self.cerrar(linea); self.cur = Some((full, o, txt, key.clone(), sz)); }
            *tm = *tm * Affine::translate((tx, 0.0));
            let fin = self.vp * ctm * *tm * Affine::new([ts.fs * ts.th, 0.0, 0.0, ts.fs, 0.0, ts.rise]) * Point::ORIGIN;
            if let Some(cur) = &mut self.cur { cur.1 = fin; }
        }
    }

    fn contenido(&mut self, data: &[u8], res: &Resources<'a>, ctm0: Affine, form: &str, depth: usize) {
        if depth > 12 { return; }
        let mut ctm = ctm0; let mut pila: Vec<(Affine, Ts<'a>)> = vec![];
        let mut ts = Ts { tc: 0.0, tw: 0.0, th: 1.0, tl: 0.0, fs: 1.0, rise: 0.0, mode: 0, font: None };
        let (mut tm, mut tlm) = (Affine::IDENTITY, Affine::IDENTITY);
        let mut it = hayro::hayro_syntax::content::TypedIter::new(data);
        while let Some(op) = it.next() {
            match op {
                TypedInstruction::SaveState(_) => pila.push((ctm, ts.clone())),
                TypedInstruction::RestoreState(_) => { if let Some((c, t)) = pila.pop() { ctm = c; ts = t; } }
                TypedInstruction::Transform(t) => { ctm = ctm * Affine::new([t.0.as_f64(), t.1.as_f64(), t.2.as_f64(), t.3.as_f64(), t.4.as_f64(), t.5.as_f64()]); }
                TypedInstruction::BeginText(_) => { tm = Affine::IDENTITY; tlm = Affine::IDENTITY; }
                TypedInstruction::EndText(_) => {}
                TypedInstruction::SetTextMatrix(m) => { tm = Affine::new([m.0.as_f64(), m.1.as_f64(), m.2.as_f64(), m.3.as_f64(), m.4.as_f64(), m.5.as_f64()]); tlm = tm; }
                TypedInstruction::TextFont(t) => { ts.fs = t.1.as_f64(); ts.font = self.fuente(res, &t.0, form); }
                TypedInstruction::CharacterSpacing(c) => ts.tc = c.0.as_f64(),
                TypedInstruction::WordSpacing(w) => ts.tw = w.0.as_f64(),
                TypedInstruction::HorizontalScaling(h) => ts.th = h.0.as_f64() / 100.0,
                TypedInstruction::TextLeading(l) => ts.tl = l.0.as_f64(),
                TypedInstruction::TextRise(r) => ts.rise = r.0.as_f64(),
                TypedInstruction::TextRenderingMode(r) => ts.mode = r.0.as_i64(),
                TypedInstruction::NextLine(n) => { tlm = tlm * Affine::translate((n.0.as_f64(), n.1.as_f64())); tm = tlm; }
                TypedInstruction::NextLineAndSetLeading(n) => { ts.tl = -n.1.as_f64(); tlm = tlm * Affine::translate((n.0.as_f64(), n.1.as_f64())); tm = tlm; }
                TypedInstruction::NextLineUsingLeading(_) => { tlm = tlm * Affine::translate((0.0, -ts.tl)); tm = tlm; }
                TypedInstruction::ShowText(s) => self.mostrar(ctm, &mut tm, &ts, s.0.as_bytes()),
                TypedInstruction::NextLineAndShowText(s) => { tlm = tlm * Affine::translate((0.0, -ts.tl)); tm = tlm; self.mostrar(ctm, &mut tm, &ts, s.0.as_bytes()); }
                TypedInstruction::ShowTextWithParameters(s) => { ts.tw = s.0.as_f64(); ts.tc = s.1.as_f64(); tlm = tlm * Affine::translate((0.0, -ts.tl)); tm = tlm; self.mostrar(ctm, &mut tm, &ts, s.2.as_bytes()); }
                TypedInstruction::ShowTexts(s) => {
                    for o in s.0.iter::<Object<'_>>() {
                        match o {
                            Object::Number(n) => { tm = tm * Affine::translate((-n.as_f64() / 1000.0 * ts.fs * ts.th, 0.0)); }
                            Object::String(t) => self.mostrar(ctm, &mut tm, &ts, t.as_bytes()),
                            _ => {}
                        }
                    }
                }
                TypedInstruction::XObject(x) => {
                    let Some(st) = res.get_x_object(&x.0) else { continue };
                    let d = st.dict();
                    if d.get::<Name<'_>>(b"Subtype".as_slice()).map(|n| n.as_str() != "Form").unwrap_or(true) { continue; }
                    let m = d.get::<Array<'_>>(b"Matrix".as_slice()).map(|a| { let v: Vec<f64> = a.iter::<f64>().collect(); if v.len() == 6 { Affine::new([v[0], v[1], v[2], v[3], v[4], v[5]]) } else { Affine::IDENTITY } }).unwrap_or(Affine::IDENTITY);
                    let r2 = d.get::<Dict<'_>>(b"Resources".as_slice()).map(Resources::new).unwrap_or_else(|| res.clone());
                    if let Ok(dat) = st.decoded() {
                        let key = format!("{form}/{}", x.0.as_str());
                        self.cerrar(true);
                        self.contenido(&dat, &r2, ctm * m, &key, depth + 1);
                        self.cerrar(true);
                    }
                }
                _ => {}
            }
        }
    }
}

/// La capa de texto de la página `i`, en píxeles del Original dibujado a `escala` (como pdftRuns).
pub fn texto(pdf: &Pdf, i: usize, escala: f64, cat: &Catalogo) -> Option<TextoPag> {
    let page: &Page<'_> = pdf.pages().get(i)?;
    let vp = Affine::scale(escala) * page.initial_transform(true).to_kurbo_affine();
    let mut l = Lector { cache: FontCache::new(), set: ajustes(cat), vp, fuentes: HashMap::new(), items: vec![], vis: 0, inv: 0, cur: None };
    if let Some(data) = page.page_stream() { l.contenido(data, page.resources(), Affine::IDENTITY, "", 0); }
    l.cerrar(true);
    // las incrustadas, con su mapa de caracteres rehecho (cada carácter a su letra)
    for f in l.fuentes.values_mut() { if let Some(d) = &f.datos { if let Some(n) = crate::sfnt::con_cmap(d, &f.mapa) { f.datos = Some(n); } } }
    // un escaneo con su capa de OCR invisible no es un PDF de texto: lo lee el OCR
    if l.inv > l.vis { return Some(TextoPag { tramos: vec![], fuentes: l.fuentes, vis: l.vis, inv: l.inv }); }
    let mut runs: Vec<Tramo> = vec![];
    let mut cur: Option<usize> = None;
    for it in &l.items {
        if l.fuentes.get(&it.font).map_or(false, |f| f.vertical) { cur = None; continue; }
        let [a, b, c, d, e, f] = it.m.as_coeffs();
        let size = c.hypot(d); let ang = b.atan2(a); let w = it.w;
        if it.s.is_empty() || !(size > 0.0) { if it.eol { cur = None; } continue; }
        let sp = it.s.trim().is_empty();
        if let Some(ci) = cur {
            let r = &mut runs[ci];
            let (co, si) = (r.ang.cos(), r.ang.sin());
            let du = co * (e - r.x) + si * (f - r.y); let dv = -si * (e - r.x) + co * (f - r.y); let gap = du - r.w;
            if it.font == r.font && (size - r.size).abs() <= 0.02 * r.size && (ang - r.ang).abs() < 0.01 && dv.abs() < 0.2 * r.size && gap > -0.35 * r.size && gap < (if sp { 1.2 } else { 0.9 }) * r.size {
                if !sp {
                    if gap > 0.15 * r.size && !r.text.ends_with(char::is_whitespace) && !it.s.starts_with(char::is_whitespace) { r.text.push(' '); }
                    r.text.push_str(&it.s); r.w = du + w; r.items.push(Item { u: du, s: it.s.clone(), w });
                }
                if it.eol { cur = None; }
                continue;
            }
        }
        if sp { if it.eol { cur = None; } continue; }
        runs.push(Tramo { x: e, y: f, size, ang, font: it.font.clone(), text: it.s.clone(), w, hs: a.hypot(b) / size, items: vec![Item { u: 0.0, s: it.s.clone(), w }] });
        cur = Some(runs.len() - 1);
        if it.eol { cur = None; }
    }
    for r in &mut runs { r.text = r.text.trim().to_string(); }
    runs.retain(|r| !r.text.is_empty());
    Some(TextoPag { tramos: runs, fuentes: l.fuentes, vis: l.vis, inv: l.inv })
}

trait AKurbo { fn to_kurbo_affine(&self) -> Affine; }
impl AKurbo for hayro::hayro_syntax::transform::Transform {
    fn to_kurbo_affine(&self) -> Affine { use hayro::hayro_interpret::util::TransformExt; self.to_kurbo() }
}

/// Capa candidata para la ventana. Solo se admiten fuentes estándar de un byte que podemos
/// dibujar con el catálogo local. Descartamos la página ENTERA ante imágenes, contenido
/// oculto, recortes, glifos perdidos o estilos que el editor no reproduce fielmente.
/// En la sesión se comprueba además la tinta de cada tramo contra los píxeles de la página.
pub fn texto_directo(pdf: &Pdf, i: usize, escala: f64, cat: &Catalogo) -> Option<TextoPag> {
    recrear_nucleo::entrada::atrapar(|| {
        let page = pdf.pages().get(i)?;
        let res = page.resources();
        if !escala.is_finite() || escala <= 0.0 || page.raw().contains_key(b"Annots")
            || !res.x_objects.is_empty() || !res.patterns.is_empty() { return None; }
        // Antes de llamar a texto(), que también sirve para el informe de fuentes incrustadas.
        // En la ventana no se extraen los bytes de tales fuentes ni se añaden al catálogo.
        for name in res.fonts.keys() {
            let f = res.get_font(&name)?;
            if f.get::<Name<'_>>(b"Subtype")?.as_str() != "Type1"
                || f.contains_key(b"FontDescriptor") || f.contains_key(b"ToUnicode")
                || f.contains_key(b"DescendantFonts") { return None; }
            if f.contains_key(b"Encoding")
                && !matches!(f.get::<Name<'_>>(b"Encoding")?.as_str(), "WinAnsiEncoding" | "StandardEncoding") { return None; }
            let base = f.get::<Name<'_>>(b"BaseFont")?;
            let fam = match base.as_str() {
                "Helvetica" | "Helvetica-Bold" | "Helvetica-Oblique" | "Helvetica-BoldOblique" => "Arimo",
                "Times-Roman" | "Times-Bold" | "Times-Italic" | "Times-BoldItalic" => "Tinos",
                "Courier" | "Courier-Bold" | "Courier-Oblique" | "Courier-BoldOblique" => "Cousine",
                _ => return None,
            };
            let estilo = crate::pdf_doc::nombre_pdf(base.as_str());
            cat.familia(fam)?.cara_estilo(estilo.wt, estilo.it)?;
        }
        let letras = caracteres_visibles(page)?;
        let tp = texto(pdf, i, escala, cat)?;
        (tp.vis == letras && tp.simple()).then_some(tp)
    }).ok().flatten()
}

impl TextoPag {
    pub(crate) fn simple(&self) -> bool {
        self.vis > 0 && self.inv == 0 && !self.tramos.is_empty()
            && self.fuentes.values().all(|f| !f.incrustada && f.datos.is_none()
                && !f.vertical && !f.type3 && f.subtipo == "Type1")
            && self.tramos.iter().all(|r| self.fuentes.contains_key(&r.font)
                && [r.x, r.y, r.size, r.w].iter().all(|x| x.is_finite())
                && r.size > 0.0 && r.w > 0.0 && r.ang.abs() < 1e-6 && (r.hs - 1.0).abs() < 1e-6
                && !r.text.is_empty() && !r.text.contains(|c: char| c.is_control() || c == char::REPLACEMENT_CHARACTER))
            && self.tramos.iter().map(|t| t.text.chars().count()).sum::<usize>() == self.vis
    }
}

fn caracteres_visibles(page: &Page<'_>) -> Option<usize> {
    let res = page.resources();
    // Tr, gs, Do, BI, clips, capas opcionales y operadores desconocidos pueden introducir
    // texto invisible o un segundo origen de texto. En esos casos se conserva la ruta OCR.
    use TypedInstruction::*;
    let (mut letras, mut dentro, mut pila) = (0usize, false, 0usize);
    let mut ops = page.typed_operations();
    while let Some(op) = ops.next() {
        match op {
            BeginText(_) if !dentro => dentro = true,
            EndText(_) if dentro => dentro = false,
            TextFont(t) if dentro => { res.get_font(&t.0)?; }
            ShowText(s) if dentro => letras += s.0.as_bytes().len(),
            NextLineAndShowText(s) if dentro => letras += s.0.as_bytes().len(),
            ShowTextWithParameters(s) if dentro => letras += s.2.as_bytes().len(),
            ShowTexts(s) if dentro => for item in s.0.iter::<Object<'_>>() {
                match item {
                    Object::String(t) => letras += t.as_bytes().len(),
                    Object::Number(_) => {}
                    _ => return None,
                }
            },
            SaveState(_) => pila += 1,
            RestoreState(_) => pila = pila.checked_sub(1)?,
            TextRenderingMode(m) if m.0.as_i64() == 0 => {}
            HorizontalScaling(s) if s.0.as_f64() == 100.0 => {}
            Transform(_) | SetTextMatrix(_) | NextLine(_) | NextLineAndSetLeading(_)
            | NextLineUsingLeading(_) | TextLeading(_) | TextRise(_) | CharacterSpacing(_) | WordSpacing(_)
            | RectPath(_) | MoveTo(_) | LineTo(_) | LineWidth(_) | LineCap(_) | LineJoin(_) | DashPattern(_)
            | ClosePath(_) | EndPath(_) | StrokePath(_) | CloseAndStrokePath(_) | FillPathNonZero(_)
            | FillPathEvenOdd(_) | FillAndStrokeNonZero(_) | FillAndStrokeEvenOdd(_)
            | NonStrokeColorDeviceRgb(_) | NonStrokeColorDeviceGray(_) | NonStrokeColorCmyk(_)
            | StrokeColorDeviceRgb(_) | StrokeColorDeviceGray(_) | StrokeColorCmyk(_) => {}
            _ => return None,
        }
    }
    (!dentro && pila == 0 && letras > 0).then_some(letras)
}

#[cfg(test)]
mod pruebas_directo {
    use super::*;
    const DOS_PAGINAS: &[u8] = include_bytes!("../../../prueba/formatos/documento.pdf");

    #[test]
    fn dimensiones_a_200_ppp_sin_perder_filas() {
        let escala = 200.0 / 72.0;
        for k in 1..=2000 {
            assert_eq!(lado_pdf((k * 9) as f32, escala), Some(k * 25));
        }
        assert_eq!(lado_pdf(595.0, escala), Some(1652));
        assert_eq!(lado_pdf(842.0, escala), Some(2338));
        assert_eq!(lado_pdf(0.25, escala), Some(1));
        for lado in [0.0, -1.0, f32::NAN, f32::INFINITY, 25000.0] {
            assert_eq!(lado_pdf(lado, escala), None);
        }
    }

    #[test]
    fn pdf_recupera_la_ultima_fila_sin_cambiar_el_resto() {
        let mut datos = DOS_PAGINAS.to_vec();
        let reemplazar = |b: &mut [u8], viejo: &[u8], nuevo: &[u8]| {
            let i = b.windows(viejo.len()).position(|v| v == viejo).unwrap();
            b[i..i + viejo.len()].fill(b' ');
            b[i..i + nuevo.len()].copy_from_slice(nuevo);
        };
        reemplazar(&mut datos, b"595 842", b"378 45");
        reemplazar(&mut datos, b"72 600 200 120 re", b"0 0 378 0.36 re");
        let pdf = abrir(datos).unwrap();
        let cat = Catalogo { familias: vec![] };
        let (w, h, rgba) = dibujar(&pdf, 0, 200.0 / 72.0, &cat).unwrap();
        assert_eq!((w, h, rgba.len()), (1050, 125, 1050 * 125 * 4));
        let (antes, borde) = rgba.split_at(w * (h - 1) * 4);
        assert!(antes.iter().all(|v| *v == 255));
        assert!(borde.chunks_exact(4).all(|p| p[0] < 50 && p[2] > 225 && p[3] == 255));
    }

    #[test]
    fn pdf_sin_fuente_local_conserva_la_declaracion() {
        let pdf = abrir(DOS_PAGINAS.to_vec()).unwrap();
        let vacio = Catalogo { familias: vec![] };
        for (i, n) in [52, 48].into_iter().enumerate() {
            assert_eq!(caracteres_visibles(&pdf.pages()[i]), Some(n));
            assert_eq!(fuentes_declaradas(&pdf, i), ["Helvetica"]);
            assert!(texto_directo(&pdf, i, 1.0, &vacio).is_none());
        }
    }

    #[test]
    fn pdf_rechaza_texto_oculto_imagenes_y_fuentes_ausentes() {
        // Conservamos /Length y la tabla de posiciones. La segunda línea sigue legible,
        // de modo que una extracción parcial daría una falsa impresión de éxito.
        let muestra = b"BT /F1 28 Tf 72 680 Td (Factura 2025) Tj ET";
        let inicio = DOS_PAGINAS.windows(muestra.len()).position(|v| v == muestra).unwrap();
        for cambio in ["BT /F1 28 Tf 3 Tr (oculto) Tj ET", "/Foto Do", "BI /W 1 /H 1 /BPC 8 /CS /G ID x EI",
                       "BT /F2 10 Tf (sin fuente) Tj ET", "/SinTinta gs", "BT /F1 14 Tf (sin fin) Tj"] {
            let mut b = DOS_PAGINAS.to_vec();
            let zona = &mut b[inicio..inicio + muestra.len()];
            zona.fill(b' ');
            zona[..cambio.len()].copy_from_slice(cambio.as_bytes());
            let pdf = abrir(b).unwrap();
            assert_eq!(caracteres_visibles(&pdf.pages()[0]), None, "{cambio}");
        }
    }

    #[test]
    fn pdf_no_acepta_tramos_perdidos_verticales_o_con_fuentes_incrustadas() {
        let pdf = abrir(DOS_PAGINAS.to_vec()).unwrap();
        let tp = texto(&pdf, 0, 1.0, &Catalogo { familias: vec![] }).unwrap();
        assert!(tp.simple());
        let mut parcial = tp.clone();
        parcial.tramos.pop();
        assert!(!parcial.simple());
        let mut girado = tp.clone();
        girado.tramos[0].ang = std::f64::consts::FRAC_PI_2;
        assert!(!girado.simple());
        let mut emb = tp;
        emb.fuentes.values_mut().next().unwrap().incrustada = true;
        assert!(!emb.simple());
    }
}
