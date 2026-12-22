//! Lector acotado para particiones grandes. Cada grupo tiene todo su estilo
//! en línea y carece de referencias a otros grupos. Se conserva el orden y se
//! pinta sobre el mismo lienzo. En disco sigue habiendo un único SVG estándar.
use regex::Regex;
use resvg::{tiny_skia, usvg};
use std::{ops::Range, sync::OnceLock};

const TAM: usize = 12 * 1024 * 1024;
pub(crate) const MAX: usize = 512 * 1024 * 1024;
pub(crate) struct Bloques<'a> {
    pub(crate) w: u32,
    pub(crate) h: u32,
    cabecera: &'a str,
    pub(crate) grupos: Vec<Range<usize>>,
    xml: &'a str,
}

pub(crate) fn detectar(b: &[u8]) -> Option<Bloques<'_>> {
    if b.len() < TAM || b.len() > MAX {
        return None;
    }
    leer(b)
}

pub(crate) fn leer(b: &[u8]) -> Option<Bloques<'_>> {
    if b.len() > MAX || !b.starts_with(b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"") {
        return None;
    }
    let xml = std::str::from_utf8(b).ok()?;
    let (cabecera, cuerpo) = xml.strip_suffix("\n</svg>")?.split_once('\n')?;
    static RE: OnceLock<(Regex, Regex, Regex)> = OnceLock::new();
    let (raiz,grupo,trazos)=RE.get_or_init(||(
        Regex::new(r#"\A<svg xmlns="http://www\.w3\.org/2000/svg" width="([0-9]+)" height="([0-9]+)" viewBox="0 0 ([0-9]+) ([0-9]+)">\z"#).unwrap(),
        Regex::new(r#"\A<g(?: transform="(?:translate\(-?[0-9]+(?:\.[0-9]+)? -?[0-9]+(?:\.[0-9]+)?\) ?)+")? id="zona([0-9]+)">\z"#).unwrap(),
        Regex::new(r##"\A(?:<path fill="#[0-9A-F]{6}" fill-rule="evenodd" d="M[MHVZ0-9 ]+Z"/>)+\z"##).unwrap(),
    ));
    let c = raiz.captures(cabecera)?;
    let (w, h) = (c[1].parse::<u32>().ok()?, c[2].parse::<u32>().ok()?);
    if c[1] != c[3] || c[2] != c[4] || w == 0 || h == 0 || w.checked_mul(h)? > 5_000_000 {
        return None;
    }
    let mut grupos = vec![];
    let mut inicio = cabecera.len() + 1;
    for linea in cuerpo.split('\n') {
        let k = linea.find('>')? + 1;
        if k > 4096
            || grupos.len() >= 1_000_000
            || grupo.captures(&linea[..k])?[1].parse::<usize>().ok()? != grupos.len() + 1
            || !trazos.is_match(linea[k..].strip_suffix("</g>")?)
        {
            return None;
        }
        grupos.push(inicio..inicio + linea.len());
        inicio += linea.len() + 1;
    }
    Some(Bloques {
        w,
        h,
        cabecera,
        grupos,
        xml,
    })
}

impl Bloques<'_> {
    pub(crate) fn pintar(&self, w: u32, h: u32, blanco: bool) -> Result<Vec<u8>, String> {
        self.pintar_limite(w, h, blanco, TAM)
    }
    fn pintar_limite(
        &self,
        w: u32,
        h: u32,
        blanco: bool,
        limite: usize,
    ) -> Result<Vec<u8>, String> {
        let mut pm = tiny_skia::Pixmap::new(w, h).ok_or("No hay memoria para el dibujo.")?;
        if blanco {
            pm.fill(tiny_skia::Color::WHITE);
        }
        let t =
            tiny_skia::Transform::from_scale(w as f32 / self.w as f32, h as f32 / self.h as f32);
        let mut frag = Vec::with_capacity(limite.min(self.xml.len()) + 256);
        let mut i = 0;
        while i < self.grupos.len() {
            let inicio = self.grupos[i].start;
            let mut fin = self.grupos[i].end;
            i += 1;
            while i < self.grupos.len() && self.grupos[i].end - inicio <= limite {
                fin = self.grupos[i].end;
                i += 1;
            }
            frag.clear();
            frag.extend_from_slice(self.cabecera.as_bytes());
            frag.extend_from_slice(&self.xml.as_bytes()[inicio..fin]);
            frag.extend_from_slice(b"</svg>");
            let arbol = usvg::Tree::from_data(
                &frag,
                &usvg::Options::default(),
                &usvg::Resolvers::default(),
            )
            .map_err(|e| e.to_string())?;
            resvg::render(&arbol, t, &mut pm.as_mut());
        }
        Ok(pm.take())
    }

    /// Sólo se enumeran las zonas editables, sin materializar millones de
    /// objetos individuales. Los atributos de traslación previos se conservan.
    pub(crate) fn editar(
        &self,
        cambios: &crate::nativa::Cambios,
    ) -> Result<(Vec<crate::nativa::Objeto>, Vec<u8>), String> {
        let mut objetos = Vec::with_capacity(self.grupos.len());
        let mut salida = Vec::new();
        let mut previo = 0;
        for (i, r) in self.grupos.iter().enumerate() {
            objetos.push(crate::nativa::Objeto {
                clase: "g".into(),
                id: format!("zona{}", i + 1),
                texto: None,
                referencia: None,
                fuente: None,
            });
            if let Some(c) = cambios.get(&i) {
                if c.texto.is_some() {
                    return Err("Una zona de color no contiene texto.".into());
                }
                let prefijo = "<g transform=\"";
                let existe = self.xml[r.clone()].starts_with(prefijo);
                let k = r.start + if existe { prefijo.len() } else { 2 };
                salida.extend_from_slice(&self.xml.as_bytes()[previo..k]);
                let mov = format!("translate({} {})", c.dx, c.dy);
                let cambio = if existe {
                    format!("{mov} ")
                } else {
                    format!(" transform=\"{mov}\"")
                };
                salida.extend_from_slice(cambio.as_bytes());
                previo = k;
            }
        }
        if !cambios.is_empty() {
            salida.extend_from_slice(&self.xml.as_bytes()[previo..]);
            if salida.len() > MAX || leer(&salida).is_none() {
                return Err("La copia supera los límites de partición.".into());
            }
        }
        Ok((objetos, salida))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn independiente_de_cortes_y_de_traslaciones() {
        let p = [
            [20u8, 100, 191, 255],
            [206, 20, 0, 255],
            [211, 10, 40, 255],
            [40, 10, 20, 255],
        ]
        .concat();
        let v = crate::contornos::por_tinta(&p, 2, 2).unwrap();
        let b = leer(&v.svg).unwrap();
        assert_eq!(b.pintar_limite(2, 2, false, 1).unwrap(), p);
        let mut c = crate::nativa::Cambios::new();
        c.insert(
            0,
            crate::nativa::Cambio {
                texto: None,
                dx: 1.,
                dy: 0.,
            },
        );
        let copia = b.editar(&c).unwrap().1;
        let copia2 = leer(&copia).unwrap().editar(&c).unwrap().1;
        for v in [&copia, &copia2] {
            let bloques = leer(v).unwrap();
            assert_eq!(
                bloques.pintar_limite(3, 5, true, 1).unwrap(),
                crate::trabajo::pintar_con_resvg(v, 3, 5).unwrap()
            );
            assert_eq!(bloques.pintar_limite(2, 2, false, 1).unwrap()[3], 0);
        }
        let xml = String::from_utf8(v.svg).unwrap();
        for token in [
            "<use href=\"#zona2\"/>",
            "<style/>",
            "<rect/>",
            "<image/>",
            "<script/>",
        ] {
            assert!(leer(xml.replace("</g>", &format!("{token}</g>")).as_bytes()).is_none());
        }
    }
}
