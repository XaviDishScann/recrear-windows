use super::*;
use serde::{Deserialize, Serialize};

const ERROR: &str = "La edición directa no corresponde a la página o contiene datos incorrectos.";
const MAX_META: usize = 128 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
struct Estado {
    version: u8,
    #[serde(default)]
    catalogo: Catalogo,
    huella: String,
    pagina: usize,
    tam: [usize; 2],
    particion: bool,
    seleccion: usize,
    cambios: Cambios,
    historial: Vec<Paso>,
    futuro: Vec<Paso>,
    vista: bool,
    mostrar: usize,
    zoom: usize,
    filtro: String,
    limitar: bool,
    zona: Option<Zona>,
}
impl Estado {
    fn validar(&self, objetos: &[Objeto]) -> Result<(), String> {
        self.catalogo.validar(objetos)?;
        let [w, h] = self.tam;
        let valido = |i: usize, c: Option<&Cambio>| {
            i < objetos.len()
                && c.is_none_or(|c| {
                    c.dx.abs() <= 1e6
                        && c.dy.abs() <= 1e6
                        && c.texto.as_ref().is_none_or(|s| {
                            objetos[i].texto.is_some()
                                && s.len() <= 65536
                                && !s.chars().any(char::is_control)
                        })
                })
        };
        if self.version != 1
            || self.seleccion >= objetos.len().max(1)
            || self.mostrar > 2
            || (!self.vista && self.mostrar != 0)
            || !matches!(self.zoom, 0 | 1 | 4)
            || self
                .zona
                .is_some_and(|Zona(x, y, r, b)| x > r || y > b || r > w || b > h)
            || self.cambios.iter().any(|(&i, c)| !valido(i, Some(c)))
            || self.historial.len() + self.futuro.len() > 100
            || self.historial.iter().chain(&self.futuro).any(|p| {
                p.is_empty()
                    || p.len() > objetos.len()
                    || p.windows(2).any(|v| v[0].0 >= v[1].0)
                    || p.iter().any(|(i, c)| !valido(*i, c.as_ref()))
            })
        {
            return Err(ERROR.into());
        }
        Ok(())
    }
}

impl Editor {
    pub(in crate::app) fn tomar_peticion_proyecto(&mut self) -> Option<bool> {
        self.peticion.take()
    }
    pub(in crate::app) fn documento_proyecto(&self) -> Arc<Documento> {
        self.doc.clone()
    }
    pub(in crate::app) fn aviso_proyecto(&mut self, texto: String, guardado: bool) {
        self.aviso = texto;
        if guardado {
            self.guardado = true;
            self.confirmar = false;
        }
    }
    pub(in crate::app) fn guardar_estado(&self) -> Result<Vec<u8>, String> {
        if self.rx.is_some() {
            return Err("Espera a que termine la preparación de los objetos.".into());
        }
        let doc = &self.doc;
        let fuente = doc.nativa.as_ref().ok_or(ERROR)?;
        let e = Estado {
            version: 1,
            catalogo: self.catalogo.clone(),
            huella: nativa::huella(fuente.original()),
            pagina: doc.pagina,
            tam: [doc.im.w, doc.im.h],
            particion: self.es_zonas(),
            seleccion: self.seleccion,
            cambios: self.cambios.clone(),
            historial: self.historial.clone(),
            futuro: self.futuro.clone(),
            vista: self.vista.is_some(),
            mostrar: self.mostrar,
            zoom: self.zoom,
            filtro: self.filtro.clone(),
            limitar: self.limitar,
            zona: self.zona,
        };
        e.validar(&self.objetos)?;
        let mut salida = vec![0; 4];
        serde_json::to_writer(&mut salida, &e).map_err(|e| e.to_string())?;
        let n = salida.len() - 4;
        if n > MAX_META {
            return Err("La edición directa supera los 128 MiB de ajustes.".into());
        }
        salida[..4].copy_from_slice(&(n as u32).to_le_bytes());
        if let Some(mapa) = &self.particion {
            if mapa.len() != doc.im.w * doc.im.h
                || mapa.iter().any(|&v| v as usize > self.indices.len())
            {
                return Err(ERROR.into());
            }
            salida
                .try_reserve_exact(4 * mapa.len())
                .map_err(|_| "Memoria insuficiente para el mapa de objetos.")?;
            for v in mapa.iter() {
                salida.extend_from_slice(&v.to_le_bytes());
            }
        }
        Ok(salida)
    }
    pub(in crate::app) fn abrir_estado(datos: &[u8], doc: Arc<Documento>) -> Result<Self, String> {
        let (n, datos) = datos.split_first_chunk::<4>().ok_or(ERROR)?;
        let n = u32::from_le_bytes(*n) as usize;
        if n > MAX_META {
            return Err(ERROR.into());
        }
        let (meta, mapa) = datos.split_at_checked(n).ok_or(ERROR)?;
        let e: Estado = serde_json::from_slice(meta).map_err(|_| ERROR)?;
        let fuente = doc.nativa.as_ref().ok_or(ERROR)?;
        let (w, h) = (doc.im.w, doc.im.h);
        if e.pagina != doc.pagina
            || e.tam != [w, h]
            || e.huella != nativa::huella(fuente.original())
        {
            return Err(ERROR.into());
        }
        let objetos = fuente.objetos()?;
        e.validar(&objetos)?;
        let mut editor = Self {
            objetos,
            catalogo: e.catalogo,
            seleccion: e.seleccion,
            cambios: e.cambios,
            historial: e.historial,
            futuro: e.futuro,
            zoom: e.zoom,
            filtro: e.filtro,
            limitar: e.limitar,
            zona: e.zona,
            guardado: true,
            ..Self::base(doc.clone())
        };
        if e.particion {
            if w.checked_mul(h).and_then(|n| n.checked_mul(4)) != Some(mapa.len()) {
                return Err(ERROR.into());
            }
            editor.indices = editor
                .objetos
                .iter()
                .enumerate()
                .filter_map(|(i, o)| (o.clase == "g").then_some(i))
                .collect();
            let mut ids = Vec::with_capacity(mapa.len() / 4);
            for b in mapa.chunks_exact(4) {
                let i = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
                if i as usize > editor.indices.len() {
                    return Err(ERROR.into());
                }
                ids.push(i);
            }
            editor.particion = Some(ids.into());
        } else if !mapa.is_empty() {
            return Err(ERROR.into());
        }
        if e.vista {
            editor.restaurar_vista = Some(e.mostrar);
            editor.previsualizar(doc);
        }
        Ok(editor)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    const DIBUJO: &[u8] = include_bytes!("../../../comprobar/dibujo.svg");
    fn svg(bytes: &[u8]) -> Result<Arc<Documento>, String> {
        trabajo::abrir_bytes_nivel("original.svg", bytes, 0, 1).map(Arc::new)
    }
    fn desplazar(dx: f64) -> Cambio {
        Cambio {
            dx,
            dy: 1.25,
            texto: None,
        }
    }
    fn esperar(e: &mut Editor) -> Result<(), String> {
        let ctx = egui::Context::default();
        let doc = e.doc.clone();
        let t = std::time::Instant::now();
        while e.rx.is_some() {
            if t.elapsed().as_secs() > 15 {
                return Err("Espera agotada.".into());
            }
            e.recibir(&ctx, &doc);
            std::thread::sleep(Duration::from_millis(5));
        }
        if e.aviso.is_empty() {
            Ok(())
        } else {
            Err(e.aviso.clone())
        }
    }

    #[test]
    fn proyecto_svg_objetos_comprobados_y_rehacer() -> Result<(), String> {
        let doc = svg(DIBUJO)?;
        let mut e = Editor::abrir(doc.clone());
        esperar(&mut e)?;
        e.seleccion = 1;
        e.filtro = "circle".into();
        e.zoom = 4;
        e.zona = Some(Zona(4, 12, 140, 170));
        e.limitar = true;
        e.cambiar(1, desplazar(0.9876543210987654));
        e.cambiar(2, desplazar(-23.75));
        e.navegar(false);
        e.previsualizar(doc.clone());
        esperar(&mut e)?;
        e.mostrar = 2;
        let vista = e.vista.as_ref().unwrap().datos.clone();
        assert!(vista != DIBUJO);
        let datos = e.guardar_estado()?;
        drop(e);
        assert!(Editor::abrir_estado(&datos[1..], doc.clone()).is_err());
        let mut r = Editor::abrir_estado(&datos, doc.clone())?;
        esperar(&mut r)?;
        assert!(r.guardar_estado()? == datos);
        assert_eq!(r.zona, Some(Zona(4, 12, 140, 170)));
        assert_eq!(r.mostrar, 2);
        assert_eq!(r.cambios[&1], desplazar(0.9876543210987654));
        assert!(r.vista.as_ref().unwrap().datos == vista);
        r.navegar(true);
        assert_eq!(r.cambios[&2], desplazar(-23.75));
        r.navegar(false);
        r.navegar(false);
        assert!(r.cambios.is_empty());
        assert!(doc.nativa.as_ref().unwrap().aplicar(&r.cambios)? == DIBUJO);
        Ok(())
    }

    #[test]
    fn proyecto_texto_pdf_en_segunda_pagina() -> Result<(), String> {
        let pdf = include_bytes!("../../../comprobar/documento.pdf");
        let d = Arc::new(trabajo::abrir_bytes_nivel("dos páginas.pdf", pdf, 1, 1)?);
        let mut e = Editor::abrir(d.clone());
        esperar(&mut e)?;
        let i = e
            .objetos
            .iter()
            .position(|o| o.texto.as_deref() == Some("Pagina 2"))
            .ok_or("Falta el texto de la segunda página.")?;
        e.seleccion = i;
        let texto = "Prueba de proyecto";
        e.cambiar(
            i,
            Cambio {
                texto: Some(texto.into()),
                ..Default::default()
            },
        );
        let datos = e.guardar_estado()?;
        drop(e);
        let otra = Arc::new(trabajo::abrir_bytes_nivel("dos páginas.pdf", pdf, 0, 1)?);
        assert!(Editor::abrir_estado(&datos, otra).is_err());
        let mut r = Editor::abrir_estado(&datos, d.clone())?;
        assert!(r.guardar_estado()? == datos);
        let original = d.nativa.as_ref().unwrap();
        let salida = original.aplicar(&r.cambios)?;
        let editado = nativa::Fuente::de("copia.pdf", &salida, 1).unwrap();
        assert_eq!(editado.objetos()?[i].texto.as_deref(), Some(texto));
        r.navegar(false);
        assert!(original.aplicar(&r.cambios)? == pdf);
        Ok(())
    }

    #[test]
    fn proyecto_zonas_conserva_mapa_y_rechaza_indices_invalidos() -> Result<(), String> {
        let original = svg(DIBUJO)?;
        let p = crate::contornos::por_tinta(&original.im.rgba, original.im.w, original.im.h)?;
        let d = svg(&p.svg)?;
        let mut e = Editor::zonas(d.clone(), p.mapa.clone().into());
        esperar(&mut e)?;
        let i = e.indices[0];
        e.seleccion = i;
        e.cambiar(i, desplazar(6.25));
        let mut datos = e.guardar_estado()?;
        drop(e);
        assert!(Editor::abrir_estado(&datos, original).is_err());
        let r = Editor::abrir_estado(&datos, d.clone())?;
        assert!(r.guardar_estado()? == datos);
        assert!(r.particion.as_deref() == Some(p.mapa.as_slice()));
        assert_eq!(r.cambios[&i], desplazar(6.25));
        *datos.last_mut().unwrap() = 255;
        assert!(Editor::abrir_estado(&datos, d).is_err());
        Ok(())
    }
}
