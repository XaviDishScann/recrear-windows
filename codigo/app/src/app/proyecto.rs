//! Instantáneas independientes de la ruta de entrada y de las texturas de GPU.
mod archivo;
mod fuentes;
mod interfaz;
use super::*;
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Instant,
};

#[derive(Default)]
pub(super) struct Proyecto {
    pub(super) ruta: Option<PathBuf>,
    migracion: bool,
    respaldo: Option<PathBuf>,
    ultima: Option<Instant>,
    pub(super) estado: String,
    pub(super) modificado: bool,
    fallo_cierre: Option<String>,
    descartar: bool,
    pub(super) peticion: Option<Accion>,
}
#[derive(Clone, Copy)]
pub(super) enum Accion {
    Abrir,
    Guardar,
    Copia,
    Recuperar,
}

fn guardar_doc(e: &mut archivo::Escritor, id: u8, d: &trabajo::Documento) -> Result<(), String> {
    e.json(
        id,
        &(
            d.im.w,
            d.im.h,
            d.im.jpeg,
            d.im.ori,
            d.muestreo,
            &d.nombre,
            d.dpi,
            d.pagina,
            d.paginas,
            &d.texto_pdf,
            &d.fuentes_pdf,
        ),
    )?;
    e.poner(id + 1, &d.im.rgba)?;
    if let Some(b) = &d.im.premul {
        e.poner(id + 2, b)?;
    }
    if let Some(n) = &d.nativa {
        e.poner(id + 3, n.original())?;
    }
    if let Some(c) = &d.capas_psd {
        e.poner(id + 4, &c.guardar_estado()?)?;
    }
    Ok(())
}
fn cargar_doc(l: &mut archivo::Lector, id: u8) -> Result<Arc<trabajo::Documento>, String> {
    let (w, h, jpeg, ori, muestreo, nombre, dpi, pagina, paginas, texto_pdf, fuentes_pdf): (
        usize,
        usize,
        bool,
        u16,
        u8,
        String,
        u32,
        usize,
        usize,
        Option<recrear_texto::pdf::TextoPag>,
        Vec<String>,
    ) = l.json(id)?;
    let rgba = l.sacar(id + 1)?;
    let premul = if l.tiene(id + 2) {
        Some(l.sacar(id + 2)?)
    } else {
        None
    };
    if w == 0
        || h == 0
        || w.checked_mul(h).and_then(|n| n.checked_mul(4)) != Some(rgba.len())
        || premul.as_ref().is_some_and(|x| x.len() != rgba.len())
        || pagina >= paginas
        || muestreo == 0
        || nombre.contains(['/', '\\', '\0', ':'])
        || nombre == ".."
    {
        return Err("Dimensiones, página o nombre de documento inválidos.".into());
    }
    let nativa = if l.tiene(id + 3) {
        Some(
            crate::nativa::Fuente::de(&nombre, &l.sacar(id + 3)?, pagina)
                .ok_or("Documento vectorial incompleto.")?,
        )
    } else {
        None
    };
    let capas_psd = if l.tiene(id + 4) {
        Some(crate::capas::Plano::abrir_estado(&l.sacar(id + 4)?, w, h)?)
    } else {
        None
    };
    Ok(Arc::new(trabajo::Documento {
        im: recrear_nucleo::entrada::Imagen {
            w,
            h,
            rgba,
            jpeg,
            premul,
            ori,
        },
        nativa,
        capas_psd,
        ruta: PathBuf::new(),
        muestreo,
        nombre,
        dpi,
        pagina,
        paginas,
        texto_pdf,
        fuentes_pdf,
    }))
}

impl App {
    pub fn ruta_proyecto(&self) -> Option<&Path> {
        self.proyecto.ruta.as_deref()
    }
    fn escribir_proyecto(&mut self, p: &Path) -> Result<(), String> {
        if self.ocupado.is_some() {
            return Err("Espera a que termine el proceso en curso.".into());
        }
        let d = self.doc.as_ref().ok_or("Abre un documento primero.")?;
        if let Some(est) = self.estudio.as_mut() {
            est.repintar();
        }
        archivo::guardar(p, |e| {
            guardar_doc(e, 1, d)?;
            if let Some(t) = &self.edicion {
                e.poner(29, &t.estado()?)?;
            }
            if !self.unidad.paginas.is_empty() {
                let mut datos = Vec::new();
                for (num, b) in &self.unidad.paginas {
                    if datos.len() + 12 + b.len() > 1024 * 1024 * 1024 {
                        return Err("Los datos de otras páginas superan 1 GiB.".into());
                    }
                    datos.extend_from_slice(&(*num as u32).to_le_bytes());
                    datos.extend_from_slice(&(b.len() as u64).to_le_bytes());
                    datos.extend_from_slice(b);
                }
                e.poner(32, &datos)?;
            }
            if let Some(c) = &self.unidad.archivo_capas {
                e.poner(30, c)?
            }
            if let Some(c) = &self.unidad.archivo_directo {
                e.poner(31, c)?
            }
            if let Some(r) = &self.rec {
                e.json(11, r)?;
                e.poner(12, &r.svg)?;
                e.poner(13, &r.pintado)?;
            }
            if let Some(t) = &self.texto {
                e.json(14, t)?;
            }
            e.json(15, &self.escrito)?;
            if let Some((_, t)) = &self.texto_estudio {
                e.json(16, t)?;
            }
            if let Some(px) = &self.pintado_texto {
                e.poner(17, px)?;
            }
            if let Some(est) = &self.estudio {
                e.poner(18, &est.guardar_estado()?)?;
                e.poner(26, &fuentes::guardar(est)?)?;
                e.poner(25, &Sha256::digest(&est.lienzo.px))?;
            }
            if let Some(c) = &self.capas {
                if !Arc::ptr_eq(d, &c.documento_proyecto()) {
                    return Err("El documento de capas ha cambiado.".into());
                }
                e.poner(19, &c.guardar_estado()?)?;
            }
            if let Some(c) = &self.directo {
                let base = c.documento_proyecto();
                if !Arc::ptr_eq(d, &base) {
                    guardar_doc(e, 6, &base)?;
                }
                e.poner(20, &c.guardar_estado()?)?;
            }
            self.catalogo.validar()?;
            e.json(27, &self.catalogo)?;
            if self.lectura_estudio.is_some() {
                e.json(28, &true)?;
            }
            e.json(21, &self.visor)?;
            e.json(22, &self.vista_estudio)?;
            e.json(
                23,
                &(
                    self.motor,
                    self.modo,
                    self.ver_dif,
                    self.muestreo,
                    self.ancho_bordes,
                    self.en_estudio,
                    self.estudio_base_editada,
                    self.cambios,
                    &self.lote_patron,
                    self.lote_png,
                    self.lote_svg,
                    self.tope_afinado,
                ),
            )?;
            if let Some(t) = &self.lote {
                e.json(24, t.as_ref())?;
            }
            Ok(())
        })
    }
    pub fn guardar_proyecto_en(&mut self, p: &Path) -> Result<(), String> {
        if !p
            .extension()
            .is_some_and(|x| x.eq_ignore_ascii_case("recrear"))
        {
            return Err("Usa la extensión .recrear para guardar el proyecto.".into());
        }
        recrear_nucleo::entrada::atrapar(|| self.escribir_proyecto(p))
            .map_err(|_| "Error al guardar el proyecto. Se conserva la versión anterior.")??;
        if let Some(t) = &mut self.edicion {
            t.guardada()
        }
        self.proyecto.ruta = Some(p.into());
        self.proyecto.migracion = false;
        self.proyecto.modificado = false;
        self.proyecto.ultima = Some(Instant::now());
        self.proyecto.estado = "Guardado y verificado".into();
        Ok(())
    }
    fn cargar_proyecto(ctx: &egui::Context, p: &Path) -> Result<Self, String> {
        let mut l = archivo::leer(p, true)?;
        let d = cargar_doc(&mut l, 1)?;
        let (w, h) = (d.im.w, d.im.h);
        let mut a = Self::default();
        a.ctx = Some(ctx.clone());
        a.doc = Some(d.clone());
        (
            a.motor,
            a.modo,
            a.ver_dif,
            a.muestreo,
            a.ancho_bordes,
            a.en_estudio,
            a.estudio_base_editada,
            a.cambios,
            a.lote_patron,
            a.lote_png,
            a.lote_svg,
            a.tope_afinado,
        ) = l.json(23)?;
        if l.tiene(11) {
            let mut r: trabajo::Recreacion = l.json(11)?;
            r.svg = l.sacar(12)?;
            r.pintado = l.sacar(13)?;
            if r.pintado.len() != d.im.rgba.len()
                || r.exacta.as_ref().is_some_and(|s| (s.w, s.h) != (w, h))
                || match &r.escena {
                    Some(trabajo::Escena::Fiel(s)) => {
                        (s.w, s.h) != (w, h)
                            || s.elements.iter().any(|e| e.ink >= s.inks.len())
                            || s.order.iter().any(|&i| i >= s.inks.len())
                    }
                    Some(trabajo::Escena::Contornos { mapa, .. }) => mapa.len() != w * h,
                    _ => false,
                }
            {
                return Err("La escena del proyecto no corresponde a la imagen.".into());
            }
            a.rec = Some(r);
        }
        a.escrito = l.json(15)?;
        if l.tiene(14) || l.tiene(16) || l.tiene(18) {
            let rs = Arc::new(trabajo::recursos_texto()?);
            if l.tiene(14) {
                let mut s: trabajo::Sesion = l.json(14)?;
                s.sc.validar_estado(w, h, Some(&rs.cat))?;
                a.lineas = s.lineas(&rs);
                if a.escrito.len() != a.lineas.len() {
                    return Err("Hay líneas de texto incompletas.".into());
                }
                a.texto = Some(s);
            }
            if l.tiene(16) {
                let mut s: trabajo::Sesion = l.json(16)?;
                s.sc.validar_estado(w, h, Some(&rs.cat))?;
                a.texto_estudio = Some((rs.clone(), s));
            }
            if l.tiene(18) {
                let cat = if l.tiene(26) {
                    fuentes::abrir(&l.sacar(26)?, rs.clone())?
                } else {
                    rs.clone()
                };
                let est = recrear_estudio::Estudio::abrir_estado(
                    &l.sacar(18)?,
                    Arc::new(d.im.rgba.clone()),
                    Some(cat),
                    w,
                    h,
                )?;
                if Sha256::digest(&est.lienzo.px)[..] != l.sacar(25)?[..] {
                    return Err("La composición no coincide píxel por píxel. Comprueba las fuentes del proyecto.".into());
                }
                a.estudio = Some(est);
            }
            a.recursos = Some(rs);
        }
        if l.tiene(19) {
            a.capas = Some(capas_ui::Editor::abrir_estado(&l.sacar(19)?, d.clone())?);
        }
        if l.tiene(20) {
            let base = if l.tiene(6) {
                cargar_doc(&mut l, 6)?
            } else {
                d.clone()
            };
            a.directo = Some(directo::Editor::abrir_estado(&l.sacar(20)?, base)?);
        }
        if a.en_estudio && a.estudio.is_none()
            || a.directo.is_some() && a.capas.is_some()
            || a.rec.is_none() && (a.estudio.is_some() || a.texto.is_some() || l.tiene(17))
        {
            return Err("Estado de edición incompleto.".into());
        }
        if l.tiene(27) {
            a.catalogo = l.json(27)?;
            a.catalogo.validar()?;
        }
        a.visor = l.json(21)?;
        a.visor.comprobar_proyecto(w, h)?;
        a.vista_estudio = l.json(22)?;
        a.vista_estudio.restaurar_revision(w, h)?;
        a.vista_estudio.texto_listo = a.estudio.is_some() && a.texto_estudio.is_some();
        if l.tiene(24) {
            let t: trabajo::TablaLotes = l.json(24)?;
            if t.cols.is_empty() || t.filas.iter().any(|fila| fila.len() != t.cols.len()) {
                return Err("Tabla del proyecto dañada.".into());
            }
            a.lote = Some(Arc::new(t));
        }
        a.tex_orig = Some(textura(ctx, "original", w, h, &d.im.rgba));
        if l.tiene(17) {
            let px = l.sacar(17)?;
            if px.len() != d.im.rgba.len() {
                return Err("Vista previa incompleta.".into());
            }
            a.poner_pintado(ctx, px);
        } else if let Some(r) = &a.rec {
            a.poner_pintado(ctx, r.pintado.clone());
            a.pintado_texto = None;
        }
        let reanudar = l.tiene(28) && l.json::<bool>(28)?;
        a.proyecto.migracion = !l.tiene(29);
        if l.tiene(29) {
            let t = crate::creativo::Taller::cargar_estado(&l.sacar(29)?)?;
            if t.dimensiones() != (w, h) {
                return Err("El lienzo no corresponde al documento.".into());
            }
            a.edicion = Some(t);
        }
        if l.tiene(32) {
            let datos = l.sacar(32)?;
            let mut b = datos.as_slice();
            while !b.is_empty() {
                let error = "Página de proyecto incompleta o repetida.";
                if b.len() < 12 {
                    return Err(error.into());
                }
                let i = u32::from_le_bytes(b[..4].try_into().unwrap()) as usize;
                let tam = u64::from_le_bytes(b[4..12].try_into().unwrap()) as usize;
                if i >= d.paginas
                    || i == d.pagina
                    || tam > b.len() - 12
                    || a.unidad.paginas.contains_key(&i)
                {
                    return Err(error.into());
                }
                b = &b[12..];
                crate::creativo::Taller::cargar_estado(&b[..tam])?;
                a.unidad.paginas.insert(i, b[..tam].to_vec());
                b = &b[tam..];
            }
        }
        if l.tiene(30) {
            a.unidad.archivo_capas = Some(l.sacar(30)?)
        }
        if l.tiene(31) {
            a.unidad.archivo_directo = Some(l.sacar(31)?)
        }
        l.terminar()?;
        if reanudar && a.texto_estudio.is_none() && a.texto.is_none() {
            a.leer_para_estudio();
        }
        a.proyecto.ruta = Some(p.into());
        a.proyecto.estado = "Proyecto abierto".into();
        a.proyecto.ultima = Some(Instant::now());
        Ok(a)
    }
    pub fn abrir_proyecto_en(&mut self, ctx: &egui::Context, p: &Path) -> Result<(), String> {
        if self.ocupado.is_some() {
            return Err("Espera a que finalice el trabajo en curso.".into());
        }
        let mut a = recrear_nucleo::entrada::atrapar(|| Self::cargar_proyecto(ctx, p))
            .map_err(|_| "El proyecto no se pudo validar. Se mantiene la sesión actual.")??;
        self.antes_de_sustituir()?;
        a.preparado = self.preparado;
        a.unidad.prueba_anterior = self.unidad.prueba_anterior;
        a.piloto = std::mem::take(&mut self.piloto);
        *self = a;
        ctx.request_repaint();
        Ok(())
    }
}
