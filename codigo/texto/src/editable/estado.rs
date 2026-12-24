//! Estado duradero del editor. Las cachés nativas se reconstituyen con recursos locales.
use super::{Caja, Catalogo, Documento, EscenaDoc, Pieza, cuadricula};
use serde::{Deserialize, Deserializer};

// Los descriptores son constantes de la aplicación. Nunca se filtran cadenas del archivo
// con Box::leak ni se permite que una etiqueta desconocida cambie la composición.
pub type Etiqueta = &'static str;
const ETIQUETAS: &[Etiqueta] = &[
    "",
    "ocr",
    "pdf",
    "ocr_verified",
    "lectura dudosa",
    "vec",
    "exacta",
    "mano",
    "left",
    "right",
    "center",
    "line",
    "list",
    "paragraph",
    "box",
    "base",
    "top",
    "middle",
    "bottom",
    "review",
    "wrap",
    "shrink",
    "upper",
    "lower",
    "as-is",
    "no_cabe",
    "espaciado",
    "tamaño",
    "en dos líneas",
    "parrafo_unido",
    "sum",
    "product",
    "percent",
    "half_up",
    "half_even",
    "up",
    "down",
];

fn conocida<E: serde::de::Error>(s: String) -> Result<Etiqueta, E> {
    ETIQUETAS
        .iter()
        .copied()
        .find(|&k| k == s)
        .ok_or_else(|| E::custom("Etiqueta de edición desconocida"))
}
pub fn etiqueta<'de, D: Deserializer<'de>>(d: D) -> Result<Etiqueta, D::Error> {
    conocida(String::deserialize(d)?)
}
pub fn opcional<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Etiqueta>, D::Error> {
    Option::<String>::deserialize(d)?.map(conocida).transpose()
}

pub mod bytes {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(v: &[u8], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&STANDARD.encode(v))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        let datos = std::borrow::Cow::<'de, str>::deserialize(d)?;
        STANDARD
            .decode(datos.as_bytes())
            .map_err(serde::de::Error::custom)
    }
}

fn color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
}

fn coordenadas(q: &[f64]) -> bool {
    q.iter().all(|v| v.abs() <= 100_000_000.)
}

impl Pieza {
    pub fn validar_estado(&self, w: usize, h: usize) -> Result<(), String> {
        if !color(&self.fill)
            || !coordenadas(&self.bb)
            || !self.z.is_finite()
            || self.paths.iter().any(|p| {
                p.len() < 3
                    || p.iter()
                        .any(|n| !coordenadas(&[n.x, n.y, n.ix, n.iy, n.ox, n.oy]))
            })
        {
            return Err("Geometría o color de pieza inválido".into());
        }
        if let Some(runs) = &self.runs {
            if runs.len() % 3 != 0
                || runs.chunks_exact(3).any(|s| {
                    s[0] < 0
                        || s[1] < 0
                        || s[2] <= 0
                        || s[1] as usize >= h
                        || s[0].checked_add(s[2]).is_none_or(|fin| fin as usize > w)
                })
            {
                return Err("Tramo de píxeles fuera de la imagen".into());
            }
        }
        Ok(())
    }
}

/// Compartir los tipos entre las cajas actuales y el historial evita cargar una fuente
/// completa por cada vez que se haya editado una línea.
#[derive(Default)]
pub struct Perfiles(cuadricula::Tipos);

impl Caja {
    pub fn familia_perfil(&self) -> Option<&str> {
        self.raster.as_ref().map(cuadricula::Perfil::familia)
    }

    pub fn validar_estado(
        &mut self,
        cat: Option<&Catalogo>,
        perfiles: &mut Perfiles,
    ) -> Result<(), String> {
        if !color(&self.fill)
            || !coordenadas(&self.bb)
            || !self.z.is_finite()
            || !coordenadas(&[
                self.x,
                self.y,
                self.max_width,
                self.lead,
                self.tracking,
                self.shift,
                self.ws,
                self.justo,
                self.esc,
                self.min_size,
                self.max_h,
            ])
            || !(self.size > 0. && self.size <= 65536.)
            || self.segs.is_empty()
            || self
                .t
                .as_ref()
                .is_some_and(|t| !coordenadas(&[t.dx, t.dy, t.rot]))
            || self
                .doc_geo
                .iter()
                .any(|g| !coordenadas(&g.p) || !coordenadas(&[g.size]))
            || self.doc_offs.iter().any(|&i| i > 100_000_000)
            || self
                .sem
                .spans
                .iter()
                .any(|s| s.start > s.end || s.end > 100_000_000)
        {
            return Err("Caja de texto incompatible o fuera de rango".into());
        }
        let cat = cat
            .filter(|cat| super::cara_caja(cat, self).is_some())
            .ok_or_else(|| {
                format!(
                    "Falta la fuente {} para abrir el proyecto sin cambiar su aspecto",
                    self.font
                )
            })?;
        if let Some(p) = &mut self.raster {
            p.restaurar(cat, &mut perfiles.0)?;
        }
        Ok(())
    }
}

impl Documento {
    pub fn validar_estado(&self) -> Result<(), String> {
        if self
            .variables
            .iter()
            .flat_map(|v| &v.instances)
            .any(|s| s.start > s.end || s.end > 100_000_000)
            || self.relations.iter().any(|r| match r.kind {
                "product" => r.of.len() != 2,
                "percent" => r.of.len() != 1 || r.pct.is_none(),
                "sum" => r.of.is_empty(),
                _ => true,
            })
        {
            return Err("Referencia de documento inválida".into());
        }
        Ok(())
    }
}

impl EscenaDoc {
    pub fn validar_estado(
        &mut self,
        w: usize,
        h: usize,
        cat: Option<&Catalogo>,
    ) -> Result<(), String> {
        self.validar_con_perfiles(w, h, cat, &mut Perfiles::default())
    }

    pub fn validar_con_perfiles(
        &mut self,
        w: usize,
        h: usize,
        cat: Option<&Catalogo>,
        perfiles: &mut Perfiles,
    ) -> Result<(), String> {
        let n = w
            .checked_mul(h)
            .filter(|&n| (1..=100_000_000).contains(&n))
            .ok_or("Tamaño de imagen inválido")?;
        if self.w != w as f64
            || self.h != h as f64
            || !color(&self.background)
            || self
                .orig
                .as_ref()
                .is_some_and(|o| (o.w, o.h, o.rgba.len()) != (w, h, n * 4))
            || self.prob_texto.as_ref().is_some_and(|m| {
                (m.iw, m.ih) != (w, h)
                    || m.w == 0
                    || m.h == 0
                    || m.w.checked_mul(m.h) != Some(m.p.len())
                    || m.p.iter().any(|p| !p.is_finite())
            })
            || self.n_fondo > u64::MAX / 2
            || self
                .pend
                .iter()
                .flat_map(|p| &p.1)
                .any(|&i| i >= self.piezas.len())
        {
            return Err(
                "La escena no coincide con las dimensiones o referencias del proyecto".into(),
            );
        }
        for m in self.masc.get_mut().values().flatten() {
            if m.x0 < 0
                || m.y0 < 0
                || m.w == 0
                || m.h == 0
                || m.w > w
                || m.h > h
                || m.x0 as usize > w - m.w
                || m.y0 as usize > h - m.h
                || [m.letra.len(), m.huella.len(), m.grueso.len()] != [m.w * m.h; 3]
            {
                return Err("Máscara de texto dañada".into());
            }
        }
        if let Some(doc) = &self.doc {
            doc.validar_estado()?;
        }
        for p in &self.piezas {
            p.validar_estado(w, h)?;
        }
        for c in &mut self.cajas {
            c.validar_estado(cat, perfiles)?;
        }
        Ok(())
    }
}
