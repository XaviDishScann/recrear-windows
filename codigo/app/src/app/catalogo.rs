//! Catálogo desde Estudio. Los vínculos se hacen por identificador de caja.
//! Cada registro parte de la misma plantilla, incluida su geometría subpíxel.
use super::*;
use recrear_estudio::{Estilo, Estudio, Ref};
use recrear_texto::editable::{self, Caja};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
mod panel;

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Catalogo {
    pub tabla: Option<trabajo::TablaLotes>,
    pub columnas: BTreeMap<String, usize>,
    pub fila: usize,
    pub abierto: bool,
    aprobados: BTreeMap<usize, Vec<String>>,
    estilo: BTreeSet<String>,
    origen: String,
    #[serde(skip)]
    nota: String,
    #[serde(skip)]
    previa: Option<egui::TextureHandle>,
    #[serde(skip)]
    revision: Vec<(usize, String)>,
}

fn coincide(a: &Caja, b: &Caja) -> bool {
    a.font == b.font
        && a.it == b.it
        && (a.peso() - b.peso()).abs() <= 0.01
        && (a.size - b.size).abs() <= 0.03 * a.size
        && (a.tracking - b.tracking).abs() <= 0.25
        && (a.esc - b.esc).abs() <= 0.02
        && a.fill.eq_ignore_ascii_case(&b.fill)
}
fn numero_dudoso(s: &str) -> bool {
    s.split_whitespace().any(|p| {
        let dig = p.chars().filter(char::is_ascii_digit).count();
        dig > 0
            && p.chars().any(|x| "oOiIl|".contains(x))
            && p.chars().all(|x| !x.is_alphabetic() || "oOiIl".contains(x))
    })
}

fn rect(c: &Caja) -> [f64; 4] {
    let [x, y, w, h] = c.bb;
    let (dx, dy, a) =
        c.t.as_ref()
            .map_or((0., 0., 0.), |g| (g.dx, g.dy, g.rot.to_radians()));
    let (s, k) = (a.sin().abs(), a.cos().abs());
    let (u, v) = (0.5 * (k * w + s * h), 0.5 * (s * w + k * h));
    [
        x + dx + w / 2. - u,
        y + dy + h / 2. - v,
        x + dx + w / 2. + u,
        y + dy + h / 2. + v,
    ]
}
fn cruza(a: &Caja, b: &Caja) -> bool {
    let a = rect(a);
    let b = rect(b);
    a[0].max(b[0]) < a[2].min(b[2]) && a[1].max(b[1]) < a[3].min(b[3])
}

impl Catalogo {
    pub fn validar(&self) -> Result<(), String> {
        if let Some(t) = &self.tabla {
            if t.cols.is_empty()
                || self.fila >= t.filas.len()
                || t.filas.iter().any(|r| r.len() != t.cols.len())
                || self.columnas.values().any(|&i| i >= t.cols.len())
            {
                return Err("La tabla del catálogo contiene referencias inválidas.".into());
            }
        } else if !self.columnas.is_empty() {
            return Err("Faltan los datos del catálogo.".into());
        }
        Ok(())
    }
    pub fn cargar(&mut self, e: &Estudio, ruta: &Path) -> Result<(), String> {
        let t = trabajo::leer_datos(ruta)?;
        let mut cols = BTreeMap::new();
        for c in
            e.sc.cajas
                .iter()
                .filter(|c| !c.del && !c.edit.locked && !c.id.is_empty())
        {
            let cadena = c.plain();
            if let Some(i) = trabajo::columna_de(&cadena, &t.cols).or_else(|| {
                let v = cadena.trim().strip_prefix("{{")?.strip_suffix("}}")?;
                trabajo::columna_de(v.trim(), &t.cols)
            }) {
                cols.insert(c.id.clone(), i);
            }
        }
        self.aprobados.clear();
        self.tabla = Some(t);
        self.columnas = cols;
        self.fila = 0;
        self.invalidar();
        self.nota = format!(
            "{} vínculos propuestos. Revisa la primera fila.",
            self.columnas.len()
        );
        Ok(())
    }
    pub fn sugerir_estilo(&mut self, e: &Estudio, i: usize) -> usize {
        self.estilo.clear();
        let Some(a) = e.sc.cajas.get(i).filter(|c| !c.del) else {
            return 0;
        };
        self.origen = a.id.clone();
        let original = e.estilo_inicial(i).unwrap_or(a);
        for (j, b) in e.sc.cajas.iter().enumerate() {
            if j != i && !b.del && !b.edit.locked && (coincide(original, b) || coincide(a, b)) {
                self.estilo.insert(b.id.clone());
            }
        }
        self.estilo.len()
    }
    pub fn aplicar_estilo(&mut self, e: &mut Estudio) -> Result<usize, String> {
        let a =
            e.sc.cajas
                .iter()
                .find(|c| c.id == self.origen && !c.del)
                .ok_or("Elige un texto como modelo.")?;
        let cambio = Estilo {
            font: Some(a.font.clone()),
            wt: Some(a.wt),
            peso: a.peso_fino.map(|_| a.peso()),
            it: Some(a.it),
            size: Some(a.size),
            tracking: Some(a.tracking),
            ws: Some(a.ws),
            esc: Some(a.esc),
        };
        let elegidas: Vec<_> =
            e.sc.cajas
                .iter()
                .enumerate()
                .filter(|(_, b)| {
                    !b.del && !b.edit.locked && b.id != self.origen && self.estilo.contains(&b.id)
                })
                .map(|(j, _)| Ref::C(j))
                .collect();
        if e.cat.is_none() || elegidas.is_empty() {
            return Err("Marca al menos un destino editable.".into());
        }
        if e.tx.is_some() {
            e.terminar_texto();
        }
        let n = elegidas.len();
        let sel = std::mem::replace(&mut e.sel, elegidas);
        e.estilo(&cambio);
        e.sel = sel;
        e.repintar();
        self.invalidar();
        Ok(n)
    }
    fn invalidar(&mut self) {
        self.previa = None;
        self.revision.clear();
        self.nota.clear();
    }
    fn cambios(&self, e: &Estudio, fila: usize) -> Result<Vec<(usize, String)>, String> {
        let t = self.tabla.as_ref().ok_or("Carga la tabla de datos.")?;
        let r = t.filas.get(fila).ok_or("Fila fuera de rango.")?;
        let mut cambios = vec![];
        let mut vistos = BTreeSet::new();
        for (i, c) in e.sc.cajas.iter().enumerate().filter(|(_, c)| !c.del) {
            let original = c.plain();
            let v = if let Some(&k) = self.columnas.get(&c.id) {
                if !vistos.insert(c.id.clone()) {
                    return Err("Identificador de caja repetido.".into());
                }
                r.get(k).ok_or("Columna fuera de rango.")?.clone()
            } else if !recrear_lotes::datos::tb_vars(&original).is_empty() {
                for v in recrear_lotes::datos::tb_vars(&original) {
                    let k = trabajo::columna_de(&v, &t.cols)
                        .ok_or_else(|| format!("Falta la columna «{v}»."))?;
                    if r.get(k).is_none_or(|x| x.trim().is_empty()) {
                        return Err(format!("Dato vacío en «{v}»."));
                    }
                }
                trabajo::rellenar(&original, &t.cols, r)
            } else {
                continue;
            };
            if c.edit.locked {
                return Err(format!("Texto protegido en «{}».", c.id));
            }
            if v.trim().is_empty() || v.len() > 16384 || v.chars().any(char::is_control) {
                return Err(format!(
                    "Texto vacío, demasiado largo o con saltos de línea en «{}».",
                    c.id
                ));
            }
            if (numero_dudoso(&v)
                || (c.doc_low && v == original && v.chars().any(|x| x.is_ascii_digit())))
                && self.aprobados.get(&fila) != Some(r)
            {
                return Err(format!("Revisa la cifra «{v}» en la tabla."));
            }
            cambios.push((i, v));
        }
        if vistos.len() != self.columnas.len() {
            return Err("Un vínculo apunta a un texto eliminado. Revisa las columnas.".into());
        }
        if cambios.is_empty() {
            return Err("Vincula al menos un texto con una columna.".into());
        }
        Ok(cambios)
    }
    fn componer(&self, base: &Estudio, fila: usize, pintar: bool) -> Result<Estudio, String> {
        if base.tx.is_some() {
            return Err("Termina de escribir antes de preparar las variantes.".into());
        }
        let cat = base
            .cat
            .as_deref()
            .ok_or("Espera a que termine la lectura de texto.")?
            .cat();
        let cambios = self.cambios(base, fila)?;
        let mut e = base.variante();
        for (i, v) in &cambios {
            e.poner_texto(*i, v);
        }
        for (i, c) in base.sc.cajas.iter().enumerate() {
            if !c.del
                && !cambios.iter().any(|(j, _)| *j == i)
                && e.sc.cajas.get(i).is_none_or(|b| b.del || b.segs != c.segs)
            {
                return Err(format!(
                    "El ajuste cambiaría otro texto en «{}». Revisa el párrafo.",
                    c.id
                ));
            }
        }
        for (i, v) in &cambios {
            let c = &e.sc.cajas[*i];
            if c.del || c.plain() != *v {
                return Err(format!("La composición modificó el texto de «{}».", c.id));
            }
            let m = editable::maquetar(c, cat);
            let [x, y, r, b] = rect(c);
            if m.broke || x < 0. || y < 0. || r > e.sc.w || b > e.sc.h {
                return Err(format!("«{}» excede el espacio disponible.", c.id));
            }
            for (j, otro) in e.sc.cajas.iter().enumerate() {
                if j != *i
                    && !otro.del
                    && cruza(c, otro)
                    && base
                        .sc
                        .cajas
                        .get(j)
                        .is_none_or(|prev| !cruza(&base.sc.cajas[*i], prev))
                {
                    return Err(format!("Solapamiento entre «{}» y «{}».", c.id, otro.id));
                }
            }
        }
        if pintar {
            e.repintar_todo();
        }
        Ok(e)
    }
    pub fn variante(&self, e: &Estudio, fila: usize) -> Result<Estudio, String> {
        self.componer(e, fila, true)
    }
    pub fn revisar(&self, e: &Estudio) -> Vec<(usize, String)> {
        let mut avisos = Vec::new();
        if let Some(t) = &self.tabla {
            for i in 0..t.filas.len() {
                if let Err(m) = self.componer(e, i, false) {
                    avisos.push((i, m));
                }
            }
        }
        avisos
    }
    pub fn exportar(
        &mut self,
        e: &Estudio,
        dir: &Path,
        svg: bool,
        png: bool,
    ) -> Result<usize, String> {
        self.validar()?;
        if !svg && !png {
            return Err("Activa SVG o PNG.".into());
        }
        let t = self.tabla.as_ref().ok_or("Carga una tabla primero.")?;
        self.revision = self.revisar(e);
        if !self.revision.is_empty() {
            return Err(format!(
                "{} filas por corregir. No se han generado archivos.",
                self.revision.len()
            ));
        }
        std::fs::create_dir(dir).map_err(|e| format!("Elige una carpeta de salida nueva. {e}"))?;
        for (fila, r) in t.filas.iter().enumerate() {
            let modelo = self.componer(e, fila, png)?;
            let prefijo = format!("{:04}-{}", fila + 1, trabajo::nombre_seguro(&r[0]));
            if svg {
                crate::nativa::guardar_copia(
                    &dir.join(format!("{prefijo}.svg")),
                    recrear_estudio::svg::svg(&modelo).as_bytes(),
                )?;
            }
            if png {
                crate::nativa::guardar_copia(
                    &dir.join(format!("{prefijo}.png")),
                    &trabajo::png_rgba(
                        modelo.sc.w as usize,
                        modelo.sc.h as usize,
                        &modelo.lienzo.px,
                    )?,
                )?;
            }
        }
        Ok(t.filas.len())
    }
}
