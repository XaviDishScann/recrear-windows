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

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn conserva_estilo_y_rechaza_nombres_ambiguos() {
        let mut lista = Lista::default();
        for n in ["ABCDEF+Arial-BoldMT", "ABCDEF+Arial-BoldMT", "abCDEF+Sans", "Mono#20Book",
            "Bad#0AName", "ABCDEF+", &"a".repeat(128)] {
            lista.agregar(Name::new(n.as_bytes()));
        }
        assert_eq!(lista.nombres.into_iter().collect::<Vec<_>>(), ["Arial-BoldMT", "Mono Book", "abCDEF+Sans"]);
    }

    // Las fuentes son solo nombres. El formulario se apunta a sí mismo y la página no dibuja texto.
    #[test]
    fn declaradas_sin_ocr_en_pagina_formulario_y_descendiente() {
        let objetos = [
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] /Resources << /Font << /A << /Subtype /Type0 /BaseFont /ZZZZZZ+Arial-BoldMT /DescendantFonts [<< /FontDescriptor << /FontName /XXXXXX+Arial-BoldMT >> >>] >> /B << /Subtype /Type0 /DescendantFonts [<< /FontDescriptor << /FontName /ExtSans-Italic >> >>] >> >> /XObject << /X 4 0 R >> >> >>",
            "<< /Type /XObject /Subtype /Form /Resources << /Font << /C << /Subtype /Type1 /BaseFont /AAAAAA+MinionPro-BoldIt >> >> /XObject << /X 4 0 R >> >> /Length 0 >>\nstream\n\nendstream",
        ];
        let mut s = String::from("%PDF-1.4\n");
        let mut tabla = String::from("xref\n0 5\n0000000000 65535 f \n");
        for (i, obj) in objetos.iter().enumerate() {
            tabla.push_str(&format!("{:010} 00000 n \n", s.len()));
            s.push_str(&format!("{} 0 obj\n{obj}\nendobj\n", i+1));
        }
        s.push_str(&format!("{tabla}trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n", s.len()));
        let pdf = crate::pdf::abrir(s.into_bytes()).unwrap();
        assert_eq!(fuentes_declaradas(&pdf, 0), ["Arial-BoldMT", "ExtSans-Italic", "MinionPro-BoldIt"]);
        assert!(fuentes_declaradas(&pdf, 1).is_empty());
    }
}
