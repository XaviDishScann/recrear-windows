use super::*;
use crate::capas::archivo::{DatosCapa, DatosPlano, Escritor, Lector};

type Paso = (Vec<DatosCapa>, usize);

#[derive(serde::Serialize, serde::Deserialize)]
struct Ficha {
    #[serde(default)]
    guia: guia::Guia,
    #[serde(default)]
    referencia: Option<usize>,
    plano: DatosPlano,
    historial: Vec<Paso>,
    futuro: Vec<Paso>,
    propuesta: Option<(DatosPlano, usize, usize)>,
    #[serde(default)]
    area_calculada: usize,
    ppp: String,
    medicion: Option<(String, MedicionBordes)>,
    activa: usize,
    seleccion: usize,
    metodo: Metodo,
    solo: bool,
    limites: bool,
    zoom: u8,
    tolerancia: u8,
    modo: u8,
    marca: i32,
    afinar_guias: bool,
    otra: usize,
    alcance: usize,
    trazos: Vec<usize>,
    mostrar_cambio: bool,
    puntos: Vec<[i32; 3]>,
}

const ERROR: &str = "La edición de capas no coincide con el lienzo o contiene índices incorrectos.";

impl Editor {
    pub(in crate::app) fn tomar_peticion_proyecto(&mut self) -> Option<bool> {
        self.peticion.take()
    }
    pub(in crate::app) fn documento_proyecto(&self) -> Arc<trabajo::Documento> {
        self.doc.clone()
    }
    pub(in crate::app) fn aviso_proyecto(&mut self, texto: String, guardado: bool) {
        self.aviso = texto;
        if guardado {
            self.editar = false;
            self.cerrar = false;
        }
    }
    pub(in crate::app) fn guardar_estado(&self) -> Result<Vec<u8>, String> {
        if self.rx.is_some() {
            return Err("Espera a que termine la operación de capas.".into());
        }
        let mut e = Escritor::default();
        let plano = e.plano(self.plano.as_ref().ok_or("No hay un plano de capas.")?);
        let historial = self
            .historial
            .iter()
            .map(|h| (e.capas(&h.capas), h.activa))
            .collect();
        let futuro = self
            .futuro
            .iter()
            .map(|h| (e.capas(&h.capas), h.activa))
            .collect();
        let propuesta = self
            .propuesta
            .as_ref()
            .map(|p| (e.plano(&p.plano), p.seleccion, e.bloque(&p.cambios)));
        let referencia = self.guia.referencia.as_deref().map(|b| e.bloque(b));
        e.terminar(&Ficha {
            guia: self.guia.clone(),
            referencia,
            plano,
            historial,
            futuro,
            propuesta,
            area_calculada: self.propuesta.as_ref().map_or(0, |p| p.area_calculada),
            ppp: self.ppp.clone(),
            medicion: self.medicion.clone(),
            activa: self.activa,
            seleccion: self.seleccion,
            metodo: self.metodo,
            solo: self.solo,
            limites: self.limites,
            zoom: self.zoom,
            tolerancia: self.tolerancia,
            modo: self.modo,
            marca: self.marca,
            afinar_guias: self.afinar_guias,
            otra: self.otra,
            alcance: self.alcance,
            trazos: self.trazos.clone(),
            mostrar_cambio: self.mostrar_cambio,
            puntos: self.puntos.clone(),
        })
    }
    pub(in crate::app) fn abrir_estado(
        datos: &[u8],
        doc: Arc<trabajo::Documento>,
    ) -> Result<Self, String> {
        let (f, mut lector) = Lector::leer::<Ficha>(datos)?;
        let (w, h) = (doc.im.w, doc.im.h);
        let plano = lector.plano(f.plano, w, h)?;
        let maximo = 2 * (w * h) as u64;
        let mut guia = f.guia;
        guia.referencia = f.referencia.map(|i| lector.bloque(i)).transpose()?;
        if !guia.validar(&plano) {
            return Err(ERROR.into());
        }
        if !guia.uniones.is_empty() {
            guia.centrar = true;
        }
        if f.activa >= plano.capas.len()
            || !(1..=MAX_CAPAS).contains(&f.seleccion)
            || f.otra >= MAX_CAPAS
            || f.alcance > 768
            || !matches!(f.zoom, 0 | 1 | 2 | 4)
            || f.modo > 4
            || !matches!(f.marca, 1 | 2)
            || f.historial.len() + f.futuro.len() > 30
            || f.medicion
                .as_ref()
                .is_some_and(|(_, m)| m.tp > maximo || m.fp > maximo || m.omitidos > maximo)
            || f.puntos.len() > if f.modo == 3 { 2048 } else { 100_000 }
            || f.puntos.iter().any(|&[x, y, z]| {
                if f.modo == 3 {
                    x as usize > w || y as usize > h || z != 0
                } else {
                    x as usize >= w || y as usize >= h || !matches!(z, 1 | 2)
                }
            })
            || f.trazos.iter().any(|&i| i >= f.puntos.len())
            || f.trazos.windows(2).any(|p| p[0] >= p[1])
        {
            return Err(ERROR.into());
        }
        let mut pasos = |lista: Vec<Paso>| {
            lista
                .into_iter()
                .map(|(c, activa)| {
                    if activa >= c.len() {
                        return Err(ERROR.to_string());
                    }
                    Ok(Historial {
                        capas: lector.capas(c)?,
                        activa,
                    })
                })
                .collect::<Result<Vec<_>, String>>()
        };
        let historial = pasos(f.historial)?;
        let futuro = pasos(f.futuro)?;
        let propuesta = if let Some((borrador, seleccion, i)) = f.propuesta {
            let plano = lector.plano(borrador, w, h)?;
            let cambios = lector.bloque(i)?;
            if seleccion >= plano.capas.len() || cambios.len() != w * h {
                return Err(ERROR.into());
            }
            let mut cuenta = [0, 0];
            for &v in cambios.iter() {
                match v {
                    0 => (),
                    1 | 2 => cuenta[v as usize - 1] += 1,
                    _ => return Err(ERROR.into()),
                }
            }
            Some(Propuesta {
                area_calculada: f.area_calculada,
                plano,
                seleccion,
                cambios: cambios.to_vec(),
                cuenta,
            })
        } else {
            None
        };
        // Recalcular los dos indicadores de la máscara al reabrir. Nunca se
        // conserva el permiso para aceptar una pérdida de precisión.
        if guia.referencia.is_some() {
            guia.evaluar(&plano, false);
            if let Some(v) = &propuesta {
                guia.evaluar(&v.plano, true);
            }
        }
        // Texturas, anclas del ratón y trabajos en segundo plano no se serializan.
        Ok(Self {
            guia,
            plano: Some(plano),
            historial,
            futuro,
            propuesta,
            extraer: f.modo == 1,
            ppp: f.ppp,
            medicion: f.medicion,
            activa: f.activa,
            seleccion: f.seleccion,
            metodo: f.metodo,
            solo: f.solo,
            limites: f.limites,
            zoom: f.zoom,
            tolerancia: f.tolerancia,
            modo: f.modo,
            marca: f.marca,
            afinar_guias: f.afinar_guias,
            otra: f.otra,
            alcance: f.alcance,
            trazos: f.trazos,
            mostrar_cambio: f.mostrar_cambio,
            puntos: f.puntos,
            ..Self::base(doc)
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    const FOTO: &[u8] = include_bytes!("../../../comprobar/castillo_foto.jpg");

    #[test]
    fn proyecto_optico_reabre_capas_sin_invocar_el_auxiliar() -> Result<(), String> {
        let doc = Arc::new(trabajo::abrir_bytes("foto.jpg", FOTO, 0)?);
        let mut e = Editor::base(doc.clone());
        let mut plano = Plano::nuevo_con_metodo(&doc, 1, Metodo::Regiones)?;
        plano.metodo = "Óptico experimental".into();
        plano.capas[0].opacidad = 91;
        plano.capas[0].nombre = "Ajuste guardado".into();
        e.metodo = Metodo::Optico;
        e.plano = Some(plano);
        let datos = e.guardar_estado()?;
        let r = Editor::abrir_estado(&datos, doc)?;
        assert!(r.rx.is_none() && r.metodo == Metodo::Optico);
        let recuperado = r.plano.as_ref().unwrap();
        assert_eq!(recuperado.metodo, "Óptico experimental");
        assert_eq!(recuperado.capas[0].opacidad, 91);
        assert_eq!(recuperado.capas[0].nombre, "Ajuste guardado");
        assert_eq!(r.guardar_estado()?, datos);
        Ok(())
    }

    #[test]
    fn proyecto_foto_psd_ediciones_historial_y_borrador() -> Result<(), String> {
        let d = trabajo::abrir_bytes("foto.jpg", FOTO, 0)?;
        let (w, h) = (d.im.w, d.im.h);
        let mut p = Plano::nuevo_con_metodo(&d, 1, Metodo::Regiones)?;
        let vertices = [
            [0, 0, 0],
            [w as i32 / 2, 0, 0],
            [w as i32 / 2, h as i32, 0],
            [0, h as i32, 0],
        ];
        p.cortar(0, &vertices, true)?;
        let inicial = p.componer(None);
        assert!(inicial == d.im.rgba);
        let psd = p.exportar_psd()?;
        let mut d = trabajo::abrir_bytes("fotografía.psd", &psd, 0)?;
        let plano = d
            .capas_psd
            .as_ref()
            .ok_or("Faltan las capas del PSD.")?
            .guardar_estado()?;
        assert!(Plano::abrir_estado(&plano, w + 1, h).is_err());
        d.capas_psd = Some(Plano::abrir_estado(&plano, w, h)?);
        let doc = Arc::new(d);
        let mut e = Editor::abrir(doc.clone());
        let mut p = e.plano.take().unwrap();
        assert!(p.componer(None) == inicial);
        e.memorizar(Historial {
            capas: p.capas.clone(),
            activa: 0,
        });
        p.capas.swap(0, 1);
        p.capas[0].nombre = "Fachada · «A»".into();
        p.capas[0].posicion = [-3, 4];
        p.capas[0].opacidad = 127;
        p.capas[0].tinta = Some([1, 56, 230]);
        p.capas[1].visible = false;
        let modificado = p.componer(None);
        assert!(modificado != inicial);
        e.memorizar(Historial {
            capas: p.capas.clone(),
            activa: 0,
        });
        p.capas[1].visible = true;
        let finalizado = p.componer(None);
        e.plano = Some(p);
        e.activa = 1;
        e.navegar(false);
        e.zoom = 4;
        e.limites = true;
        e.ppp = "600".into();
        e.modo = 3;
        e.puntos = vec![
            [0, 0, 0],
            [w as i32, 0, 0],
            [w as i32, h as i32 / 2, 0],
            [0, h as i32 / 2, 0],
        ];
        e.propuesta = Some(
            e.plano
                .clone()
                .unwrap()
                .proponer_corte(0, &e.puntos, true, false)?,
        );
        let cuenta = e.propuesta.as_ref().unwrap().cuenta;
        let datos = e.guardar_estado()?;
        drop(e);
        assert!(Editor::abrir_estado(&datos[..datos.len() - 1], doc.clone()).is_err());
        let mut r = Editor::abrir_estado(&datos, doc)?;
        assert!(r.guardar_estado()? == datos);
        assert_eq!(r.zoom, 4);
        assert!(r.limites);
        assert_eq!(r.ppp, "600");
        assert_eq!(r.propuesta.as_ref().unwrap().cuenta, cuenta);
        let vista = |e: &Editor| e.plano.as_ref().unwrap().componer(None);
        assert!(vista(&r) == modificado);
        assert_eq!(
            r.plano.as_ref().unwrap().capas[0].identidad(),
            r.futuro[0].capas[0].identidad()
        );
        r.navegar(true);
        assert_eq!(r.activa, 1);
        assert!(vista(&r) == finalizado);
        r.navegar(false);
        r.navegar(false);
        assert!(vista(&r) == inicial);
        Ok(())
    }
}
