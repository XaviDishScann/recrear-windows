use super::*;
use crate::{
    capas::{Metodo, Plano},
    trabajo,
};
use std::sync::Arc;

pub(crate) struct Division {
    indice: usize,
    origen: Capa,
    piezas: Vec<Capa>,
}
fn piezas(plano: &Plano) -> Vec<Capa> {
    plano
        .capas
        .iter()
        .map(|p| {
            let r = Foto {
                w: p.w,
                h: p.h,
                rgba: p.aplicada().into_owned(),
            };
            let mut c = Capa::nueva(
                &p.nombre,
                Contenido::Foto(Arc::new(r)),
                p.w as f32,
                p.h as f32,
                plano.w,
                plano.h,
            );
            c.geo.x = p.posicion[0] as f32 + p.w as f32 / 2.;
            c.geo.y = p.posicion[1] as f32 + p.h as f32 / 2.;
            c.fx.opacidad = p.opacidad as f32 / 255.;
            c.visible = p.visible;
            c
        })
        .collect()
}
impl Taller {
    pub(crate) fn iniciar(d: &trabajo::Documento) -> Result<Self, String> {
        let mut t = Self::abrir(Some(d))?;
        t.obra.capas[0].es_base = true;
        if let Some(plano) = &d.capas_psd {
            let prev = t.obra.clone();
            t.obra.capas = piezas(plano);
            if t.obra.validar().is_err() || t.obra.capas.is_empty() {
                t.obra = prev;
                t.nota =
                    "Vista compuesta. Abre la revisión de capas para ver el PSD completo.".into();
            } else {
                t.seleccionar(t.obra.capas.len() - 1);
            }
        }
        t.guardado = Some(t.obra.clone());
        Ok(t)
    }
    pub(crate) fn nuevo(w: usize, h: usize) -> Result<Self, String> {
        escena::revisar(w, h)?;
        let mut t = Self::abrir(None)?;
        let mut s = Escena::nueva(w, h);
        s.papel = [255; 3];
        t.reemplazar(s, None);
        t.original = Some(Arc::new(t.obra.render(1.)?));
        t.nota = "Añade texto, una imagen o una figura desde la barra izquierda.".into();
        Ok(t)
    }
    pub(crate) fn preparar_division(
        &self,
        m: Metodo,
        n: usize,
    ) -> Result<impl FnOnce() -> Result<Division, String> + Send + 'static + use<>, String> {
        let indice = self.indice;
        let origen = self
            .obra
            .capas
            .get(indice)
            .ok_or("Selecciona una imagen.")?
            .clone();
        if origen.fija {
            return Err("Desbloquea la capa antes de separarla.".into());
        }
        let (w, h) = (self.obra.w, self.obra.h);
        Ok(move || {
            let mut s = Escena::nueva(w, h);
            s.transparente = true;
            s.capas.push(origen.clone());
            let png = s.png(1.)?;
            let d = trabajo::abrir_bytes("Capa.png", &png, 0)?;
            let plano = Plano::nuevo_con_metodo(&d, n, m)?;
            let piezas = piezas(&plano);
            if piezas.is_empty() {
                return Err("La separación no produjo ninguna pieza.".into());
            }
            let mut control = Escena::nueva(w, h);
            control.transparente = true;
            control.capas = piezas.clone();
            control.validar()?;
            if control.render(1.)? != s.render(1.)? {
                return Err("La separación alteraba la capa. Se mantuvo intacta. Prueba la revisión de máscaras.".into());
            }
            Ok(Division {
                indice,
                origen,
                piezas,
            })
        })
    }
    pub(crate) fn aplicar_division(&mut self, d: Division) -> Result<(), String> {
        if self.obra.capas.get(d.indice) != Some(&d.origen) {
            return Err("La capa cambió durante el análisis. Repite la separación.".into());
        }
        let prev = self.obra.clone();
        let i = self.indice;
        let n = d.piezas.len();
        let mut prueba = prev.clone();
        prueba.capas.splice(d.indice..=d.indice, d.piezas);
        prueba.validar()?;
        if prueba.render(1.)? != prev.render(1.)? {
            return Err(
                "El modo de fusión cambia el resultado al separar. Se mantuvo la composición."
                    .into(),
            );
        }
        self.obra = prueba;
        self.seleccionar(d.indice + n - 1);
        self.registrar(prev, i, false);
        self.nota = format!("{n} capas editables · Composición verificada píxel a píxel");
        Ok(())
    }
    pub(crate) fn incorporar(&mut self, plano: &Plano) -> Result<(), String> {
        let i = self.indice;
        let prev = self.obra.clone();
        if (plano.w, plano.h) != (prev.w, prev.h) {
            return Err("Las capas no corresponden al lienzo.".into());
        }
        let mut prueba = prev.clone();
        let k = prueba.capas.iter().position(|c| c.es_base);
        let pos = k.unwrap_or(prueba.capas.len());
        if let Some(c) = k.and_then(|i| prueba.capas.get(i)) {
            if c.fija {
                return Err("Desbloquea la capa de origen antes de sustituirla.".into());
            }
            if c.geo
                != geometria::Geometria::nueva(
                    prev.w as f32 * 0.5,
                    prev.h as f32 * 0.5,
                    prev.w as f32,
                    prev.h as f32,
                )
                || c.fx != efectos::Efectos::default()
                || c.pincel != Default::default()
            {
                return Err("La base ya tiene transformaciones o retoques. Separa la capa desde Propiedades para conservarlos.".into());
            }
        }
        let grupo = piezas(plano);
        if grupo.is_empty() {
            return Err("No hay capas disponibles".into());
        }
        prueba
            .capas
            .splice(pos..pos + usize::from(k.is_some()), grupo);
        prueba.validar()?;
        self.obra = prueba;
        self.seleccionar(pos);
        self.registrar(prev, i, false);
        Ok(())
    }
    pub(crate) fn poner_base(&mut self, px: &[u8], nombre: &str) -> Result<(), String> {
        let (w, h) = (self.obra.w, self.obra.h);
        if px.len() != w * h * 4 {
            return Err("Dimensiones incompatibles.".into());
        }
        let prev = self.obra.clone();
        let i = self.indice;
        let arte = Contenido::Foto(Arc::new(Foto {
            w,
            h,
            rgba: px.to_vec(),
        }));
        if let Some(c) = self.obra.capas.iter_mut().find(|c| c.es_base) {
            if c.arte == arte {
                return Ok(());
            }
            if c.fija {
                return Err(
                    "La capa de origen está bloqueada. Desbloquéala antes de aplicar cambios."
                        .into(),
                );
            }
            c.arte = arte;
        } else {
            let mut c = Capa::nueva(nombre, arte, w as f32, h as f32, w, h);
            c.es_base = true;
            self.obra.capas.push(c);
            self.seleccionar(self.obra.capas.len() - 1);
        }
        if let Err(e) = self.obra.validar() {
            self.obra = prev;
            self.seleccionar(i);
            return Err(e);
        }
        self.registrar(prev, i, false);
        Ok(())
    }
    pub(crate) fn linea(&mut self, l: &trabajo::LineaTexto, color: [u8; 3]) -> Result<(), String> {
        let [x, y, r, b] = l.caja;
        let w = (r - x).max(1.) as f32;
        let h = (b - y).max(1.) as f32;
        let mut t = texto::Texto::linea(
            &l.texto,
            &l.fuente,
            l.grosor as f64,
            h as f64 * 0.84,
            color,
            w,
            h,
        )?;
        if l.cursiva {
            t.cursiva_ocr()?;
        }
        let mut c = Capa::nueva(
            &l.texto.chars().take(54).collect::<String>(),
            Contenido::Texto(t),
            w,
            h,
            self.obra.w,
            self.obra.h,
        );
        c.geo.x = x as f32 + w / 2.;
        c.geo.y = y as f32 + h / 2.;
        let prev = self.obra.clone();
        let i = self.indice;
        self.agregar(c);
        if self.obra.capas.len() == prev.capas.len() {
            return Err(self.nota.clone());
        }
        self.registrar(prev, i, false);
        Ok(())
    }
    pub(crate) fn aviso(&mut self, nota: String) {
        self.nota = nota
    }
    pub(crate) fn guardada(&mut self) {
        self.guardado = Some(self.obra.clone())
    }
    pub(crate) fn divisor_actual(&self) -> f32 {
        self.divisor
    }
    pub(crate) fn generacion(&self) -> u64 {
        self.cambios
    }
    pub(crate) fn dimensiones(&self) -> (usize, usize) {
        (self.obra.w, self.obra.h)
    }
    pub(crate) fn render(&self) -> Result<Vec<u8>, String> {
        Ok(self.obra.render(1.)?.rgba)
    }
    pub(crate) fn comparar_ahora(&mut self) {
        self.comparar = true
    }
    pub(crate) fn foto_activa(&self) -> bool {
        self.obra
            .capas
            .get(self.indice)
            .is_some_and(|c| matches!(c.arte, Contenido::Foto(_)))
    }
    pub(crate) fn importar_en_capa(&mut self, p: &Path) {
        let prev = self.obra.clone();
        let i = self.indice;
        self.insertar(p);
        self.registrar(prev, i, false);
    }
}
