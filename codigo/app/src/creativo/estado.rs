//! Bloque de composición del proyecto .recrear. El contenedor exterior verifica
//! el digest y comprime todo el bloque, así que los recursos se escriben en
//! crudo una sola vez. El historial comparte los mismos Arc al restaurarlo.
use super::{
    Capa, Contenido, Escena, Foto, Taller, efectos::Efectos, escena, geometria::Geometria,
    pincel::Pincel,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

const MAX_CAMBIOS: usize = 48;
const MAX_CAPAS: usize = 64;
const MAX_RECURSOS: usize = (MAX_CAMBIOS + 1) * MAX_CAPAS + 1;
const MAX_DATOS: usize = 1024 * 1024 * 1024;
const MAX_INDICE: usize = 96 * 1024 * 1024;
const ERROR: &str = "El bloque de composición es incompatible o está dañado.";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sesion {
    version: u8,
    zoom: f32,
    pan: [f32; 2],
    comparar: bool,
    divisor: f32,
    guias: bool,
    original: Option<usize>,
    cursor: usize,
    pasos: Vec<Paso>,
    recursos: Vec<Recurso>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Paso {
    w: usize,
    h: usize,
    papel: [u8; 3],
    transparente: bool,
    indice: usize,
    capas: Vec<CapaGuardada>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CapaGuardada {
    nombre: String,
    es_base: bool,
    visible: bool,
    fija: bool,
    geo: Geometria,
    fx: Efectos,
    pincel: Pincel,
    arte: Arte,
}

#[derive(Serialize, Deserialize)]
enum Arte {
    Compartido(usize),
    Editable(serde_json::Value),
}

#[derive(Serialize, Deserialize)]
enum Recurso {
    Rgba(usize, usize),
    Svg(usize),
    Texto(super::texto::Texto),
}

impl Recurso {
    fn longitud(&self) -> Result<usize, String> {
        match *self {
            Self::Rgba(w, h) => {
                escena::revisar(w, h)?;
                Ok(w * h * 4)
            }
            Self::Svg(n) if (1..=16 * 1024 * 1024).contains(&n) => Ok(n),
            // Los contornos de una caja de texto se incluyen en el índice.
            Self::Texto(_) => Ok(0),
            _ => Err(ERROR.into()),
        }
    }
}

impl Sesion {
    fn validar(&self) -> Result<(), String> {
        if self.version != 1
            || self.cursor >= self.pasos.len()
            || self.pasos.len() > MAX_CAMBIOS + 1
            || self.recursos.len() > MAX_RECURSOS
            || !(0.00001..=65536.).contains(&self.zoom)
            || !(0.0..=1.).contains(&self.divisor)
            || !self.pan.iter().all(|n| n.abs() <= 1e9)
        {
            return Err(ERROR.into());
        }
        for paso in &self.pasos {
            escena::revisar(paso.w, paso.h)?;
            if paso.capas.len() > MAX_CAPAS || paso.indice >= paso.capas.len().max(1) {
                return Err(ERROR.into());
            }
        }
        Ok(())
    }
}

#[derive(Default)]
struct Banco {
    entradas: Vec<Contenido>,
}

impl Banco {
    fn compartir(&mut self, c: &Contenido) -> usize {
        // Cada capa duplicada o retenida por Deshacer conserva su Arc original.
        if let Some(i) = self.entradas.iter().position(|a| match (c, a) {
            (Contenido::Foto(f), Contenido::Foto(g)) => Arc::ptr_eq(f, g),
            (Contenido::Vector(f), Contenido::Vector(g)) => Arc::ptr_eq(f, g),
            _ => false,
        }) {
            return i;
        }
        // Dos importaciones independientes del mismo recurso también comparten datos.
        if let Some(i) = self.entradas.iter().position(|a| a == c) {
            return i;
        }
        self.entradas.push(c.clone());
        self.entradas.len() - 1
    }

    fn paso(&mut self, obra: &Escena, indice: usize) -> Result<Paso, String> {
        obra.validar()?;
        let mut capas = Vec::with_capacity(obra.capas.len());
        for c in &obra.capas {
            let arte = match &c.arte {
                Contenido::Foto(_) | Contenido::Vector(_) | Contenido::Texto(_) => {
                    Arte::Compartido(self.compartir(&c.arte))
                }
                a => Arte::Editable(serde_json::to_value(a).map_err(|e| e.to_string())?),
            };
            capas.push(CapaGuardada {
                nombre: c.nombre.clone(),
                es_base: c.es_base,
                visible: c.visible,
                fija: c.fija,
                geo: c.geo.clone(),
                fx: c.fx.clone(),
                pincel: c.pincel.clone(),
                arte,
            });
        }
        Ok(Paso {
            w: obra.w,
            h: obra.h,
            papel: obra.papel,
            transparente: obra.transparente,
            indice,
            capas,
        })
    }

    fn preparar(&self) -> Result<(Vec<Recurso>, usize), String> {
        let mut total = 0usize;
        let mut recursos = Vec::with_capacity(self.entradas.len());
        for a in &self.entradas {
            let r = match a {
                Contenido::Foto(f) => Recurso::Rgba(f.w, f.h),
                Contenido::Vector(s) => Recurso::Svg(s.len()),
                Contenido::Texto(t) => Recurso::Texto(t.clone()),
                _ => return Err(ERROR.into()),
            };
            let n = r.longitud()?;
            if matches!(a,Contenido::Foto(f) if f.rgba.len()!=n) {
                return Err(ERROR.into());
            }
            total = total
                .checked_add(n)
                .filter(|&v| v <= MAX_DATOS)
                .ok_or("Los recursos de la composición superan 1 GiB.")?;
            recursos.push(r);
        }
        Ok((recursos, total))
    }

    fn leer(recursos: Vec<Recurso>, mut datos: &[u8]) -> Result<Self, String> {
        let mut entradas = Vec::with_capacity(recursos.len());
        for r in recursos {
            let n = r.longitud()?;
            let (bytes, resto) = datos.split_at_checked(n).ok_or(ERROR)?;
            datos = resto;
            entradas.push(match r {
                Recurso::Rgba(w, h) => Contenido::Foto(Arc::new(Foto {
                    w,
                    h,
                    rgba: bytes.to_vec(),
                })),
                Recurso::Svg(_) => Contenido::Vector(Arc::new(
                    std::str::from_utf8(bytes).map_err(|_| ERROR)?.to_owned(),
                )),
                Recurso::Texto(t) => Contenido::Texto(t),
            });
        }
        if !datos.is_empty() {
            return Err(ERROR.into());
        }
        Ok(Self { entradas })
    }

    fn escena(&self, paso: Paso) -> Result<(Escena, usize), String> {
        let mut obra = Escena::nueva(paso.w, paso.h);
        obra.papel = paso.papel;
        obra.transparente = paso.transparente;
        for capa in paso.capas {
            let arte = match capa.arte {
                Arte::Compartido(i) => self.entradas.get(i).ok_or(ERROR)?.clone(),
                Arte::Editable(valor) => {
                    // Impide introducir fotos codificadas dentro de la cabecera.
                    let objeto = valor.as_object().ok_or(ERROR)?;
                    if objeto.len() != 1
                        || objeto.contains_key("Foto")
                        || objeto.contains_key("Vector")
                    {
                        return Err(ERROR.into());
                    }
                    serde_json::from_value(valor).map_err(|_| ERROR)?
                }
            };
            obra.capas.push(Capa {
                nombre: capa.nombre,
                es_base: capa.es_base,
                visible: capa.visible,
                fija: capa.fija,
                geo: capa.geo,
                fx: capa.fx,
                pincel: capa.pincel,
                arte,
            });
        }
        obra.validar()?;
        Ok((obra, paso.indice))
    }
}

impl Taller {
    pub(crate) fn estado(&self) -> Result<Vec<u8>, String> {
        if self.atras.len() + self.adelante.len() > MAX_CAMBIOS {
            return Err(ERROR.into());
        }
        let mut banco = Banco::default();
        let original = self
            .original
            .as_ref()
            .map(|f| banco.compartir(&Contenido::Foto(f.clone())));
        let mut pasos = Vec::new();
        for (escena, indice) in &self.atras {
            pasos.push(banco.paso(escena, *indice)?);
        }
        pasos.push(banco.paso(&self.obra, self.indice)?);
        for (escena, indice) in self.adelante.iter().rev() {
            pasos.push(banco.paso(escena, *indice)?);
        }
        let (recursos, total) = banco.preparar()?;
        let sesion = Sesion {
            version: 1,
            zoom: self.zoom,
            pan: [self.pan.x, self.pan.y],
            comparar: self.comparar,
            divisor: self.divisor,
            guias: self.ver_guias,
            original,
            cursor: self.atras.len(),
            pasos,
            recursos,
        };
        sesion.validar()?;
        let mut salida = vec![0; 4];
        serde_json::to_writer(&mut salida, &sesion).map_err(|e| e.to_string())?;
        let n = salida.len() - 4;
        if n > MAX_INDICE {
            return Err("El índice de edición supera los 96 MiB.".into());
        }
        salida[..4].copy_from_slice(&(n as u32).to_le_bytes());
        salida
            .try_reserve_exact(total)
            .map_err(|_| "Memoria insuficiente al guardar la composición.")?;
        for a in banco.entradas {
            salida.extend_from_slice(match &a {
                Contenido::Foto(f) => f.rgba.as_slice(),
                Contenido::Vector(s) => s.as_bytes(),
                Contenido::Texto(_) => continue,
                _ => return Err(ERROR.into()),
            });
        }
        Ok(salida)
    }

    pub(crate) fn cargar_estado(b: &[u8]) -> Result<Self, String> {
        let (cab, resto) = b.split_at_checked(4).ok_or(ERROR)?;
        let n = u32::from_le_bytes(cab.try_into().map_err(|_| ERROR)?) as usize;
        let (meta, datos) = resto.split_at_checked(n).ok_or(ERROR)?;
        if n > MAX_INDICE || datos.len() > MAX_DATOS {
            return Err(ERROR.into());
        }
        let sesion: Sesion = serde_json::from_slice(meta).map_err(|_| ERROR)?;
        sesion.validar()?;
        let banco = Banco::leer(sesion.recursos, datos)?;
        let original = match sesion.original {
            None => None,
            Some(i) => match banco.entradas.get(i) {
                Some(Contenido::Foto(f)) => Some(f.clone()),
                _ => return Err(ERROR.into()),
            },
        };
        let mut pasos = sesion
            .pasos
            .into_iter()
            .map(|paso| banco.escena(paso))
            .collect::<Result<Vec<_>, _>>()?;
        let mut adelante = pasos.split_off(sesion.cursor + 1);
        adelante.reverse();
        let (obra, indice) = pasos.pop().ok_or(ERROR)?;
        let mut t = Self::abrir(None)?;
        t.reemplazar(obra, None);
        t.seleccionar(indice);
        t.atras = pasos;
        t.adelante = adelante;
        t.original = original;
        t.zoom = sesion.zoom;
        t.pan = egui::vec2(sesion.pan[0], sesion.pan[1]);
        t.comparar = sesion.comparar;
        t.divisor = sesion.divisor;
        t.ver_guias = sesion.guias;
        Ok(t)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn conserva_edicion_camara_original_e_historial_sin_repetir_recursos() {
        let mut t = Taller::abrir(None).unwrap();
        let (w, h) = (160, 120);
        let foto = Arc::new(Foto {
            w,
            h,
            rgba: vec![192; w * h * 4],
        });
        let mut base = Capa::nueva("Base", Contenido::Foto(foto.clone()), 160., 120., w, h);
        base.es_base = true;
        let mut s = Escena::desde(base);
        let xml=Arc::new(r#"<svg xmlns="http://www.w3.org/2000/svg" width="160" height="120"><circle cx="60" cy="60" r="30"/></svg>"#.to_string());
        s.capas.push(Capa::nueva(
            "Figura",
            Contenido::Vector(xml.clone()),
            160.,
            120.,
            w,
            h,
        ));
        t.reemplazar(s, None);
        t.original = Some(foto);
        t.zoom = 2.75;
        t.pan = egui::vec2(-230.5, 11.);
        t.ver_guias = false;
        t.comparar = true;
        t.divisor = 0.819;
        let anterior = t.obra.clone();
        t.decoracion(false);
        t.registrar(anterior, 1, false);
        let presente = t.obra.clone();
        t.obra.capas[1].geo.x += 30.4;
        t.registrar(presente.clone(), 2, false);
        let paso = t.obra.clone();
        t.obra.capas[0].pincel.comenzar([40.5, 30.]);
        t.registrar(paso.clone(), 2, false);
        let futuro = t.obra.clone();
        t.volver(false);
        t.volver(false);
        let b = t.estado().unwrap();
        let n = u32::from_le_bytes(b[..4].try_into().unwrap()) as usize;
        assert_eq!(b.len() - n - 4, w * h * 4 + xml.len());
        let mut r = Taller::cargar_estado(&b).unwrap();
        assert!(!r.cambio());
        assert_eq!(r.obra, presente);
        assert_eq!(
            (r.indice, r.zoom, r.pan, r.comparar, r.ver_guias, r.divisor),
            (2, t.zoom, t.pan, true, false, t.divisor)
        );
        assert_eq!(r.atras, t.atras);
        assert_eq!(r.adelante, t.adelante);
        assert_eq!(r.obra.render(1.).unwrap(), t.obra.render(1.).unwrap());
        assert!(
            matches!(&r.atras[0].0.capas[0].arte,Contenido::Foto(a) if Arc::ptr_eq(a,r.original.as_ref().unwrap()))
        );
        assert!(
            matches!((&r.obra.capas[1].arte,&r.adelante[0].0.capas[1].arte),
            (Contenido::Vector(a),Contenido::Vector(b)) if Arc::ptr_eq(a,b))
        );
        r.volver(false);
        assert_eq!(r.obra.capas.len(), 2);
        for estado in [presente, paso, futuro] {
            r.volver(true);
            assert_eq!(r.obra, estado);
        }
    }

    #[test]
    fn rechaza_truncamiento_referencias_y_rangos_invalidos() {
        let t = Taller::abrir(None).unwrap();
        let b = t.estado().unwrap();
        for n in [0, 2, 3, 4, b.len() - 1] {
            assert!(Taller::cargar_estado(&b[..n]).is_err());
        }
        let mut sobrante = b.clone();
        sobrante.push(0);
        assert!(Taller::cargar_estado(&sobrante).is_err());
        for i in 0..7 {
            let mut s: Sesion = serde_json::from_slice(&b[4..]).unwrap();
            match i {
                0 => s.version = 0,
                1 => s.original = Some(0),
                2 => s.divisor = -1.,
                3 => s.pasos[0].indice = 1,
                4 => s.pasos[0].capas[0].arte = Arte::Compartido(0),
                5 => s.recursos.push(Recurso::Rgba(usize::MAX, 7)),
                _ => s.cursor = 2,
            }
            let meta = serde_json::to_vec(&s).unwrap();
            let mut datos = (meta.len() as u32).to_le_bytes().to_vec();
            datos.extend_from_slice(&meta);
            assert!(Taller::cargar_estado(&datos).is_err());
        }
    }
}
