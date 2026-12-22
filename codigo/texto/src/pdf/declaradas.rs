//! Nombres que declara el documento. No se intenta adivinar la familia a partir del aspecto
//! del texto ni se lee el programa de la fuente.
use super::{Array, Dict, Name, Pdf, Resources};
use hayro::hayro_syntax::object::ObjRef;
use std::collections::{BTreeSet, HashSet};

/// Recursos de la página y sus formularios, incluidos los que podrían no haberse usado.
/// Conserva el estilo PostScript. Un nombre aquí no certifica presencia, licencia ni uso.
pub fn fuentes_declaradas(pdf: &Pdf, i: usize) -> Vec<String> {
    recrear_nucleo::entrada::atrapar(|| {
        let mut lista = Lista { restantes: 256, ..Lista::default() };
        if let Some(page) = pdf.pages().get(i) {
            lista.recursos(page.resources(), 0);
        }
        lista.nombres.into_iter().collect()
    }).unwrap_or_default()
}

#[derive(Default)]
struct Lista {
    nombres: BTreeSet<String>,
    formularios: HashSet<ObjRef>,
    restantes: usize,
}

impl Lista {
    fn agregar(&mut self, nombre: Option<Name<'_>>) {
        let Some(nombre) = nombre else { return };
        let Ok(s) = std::str::from_utf8(nombre.as_ref()) else { return };
        // Solo el prefijo de subconjunto del PDF, seis mayúsculas ASCII y «+».
        let s = s.split_once('+').filter(|(p, _)| p.len() == 6 && p.bytes().all(|b| b.is_ascii_uppercase()))
            .map_or(s, |(_, nombre)| nombre).trim();
        if s.is_empty() || s.len() > 127 || s.chars().any(|c| c.is_control()
            || matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')) { return; }
        self.nombres.insert(s.to_owned());
    }

    fn fuente(&mut self, f: &Dict<'_>) {
        self.agregar(f.get(b"BaseFont"));
        if let Some(d) = f.get::<Dict<'_>>(b"FontDescriptor") {
            self.agregar(d.get(b"FontName"));
        }
    }

    fn recursos(&mut self, res: &Resources<'_>, nivel: usize) {
        for k in res.fonts.keys() {
            if self.restantes == 0 { return; }
            self.restantes -= 1;
            let Some(f) = res.get_font(&k) else { continue };
            self.fuente(&f);
            if let Some(desc) = f.get::<Array<'_>>(b"DescendantFonts") {
                // En una fuente compuesta de tipo 0 hay un único CIDFont descendiente.
                if let Some(cid) = desc.iter::<Dict<'_>>().next() { self.fuente(&cid); }
            }
        }
        if nivel >= 6 { return; }
        for k in res.x_objects.keys() {
            if self.restantes == 0 { return; }
            self.restantes -= 1;
            if let Some(id) = res.x_objects.get_ref(&k) {
                if !self.formularios.insert(id) { continue; }
            }
            let Some(x) = res.get_x_object(&k) else { continue };
            let d = x.dict();
            if d.get::<Name<'_>>(b"Subtype").is_some_and(|n| n.as_str() == "Form") {
                if let Some(r) = d.get::<Dict<'_>>(b"Resources") {
                    self.recursos(&Resources::new(r), nivel + 1);
                }
            }
        }
    }
}
