//! Taller de ilustración por capas integrado en Recrear.
mod adorno;
mod ajuste_curva;
mod curva;
mod estado;
mod ornamento;
mod panel;
mod prueba_curva;
mod puente;
mod recorrido;
mod salida;
mod texto;
pub(crate) use panel::{Entorno, Orden, marca};
pub(crate) use puente::Division;
pub(crate) mod edicion_local;
mod efectos;
mod escena;
mod geometria;
mod pincel;
mod trazo;

mod lienzo;
use adorno::Adorno;
use egui::{Button, Color32, RichText, Ui, Vec2};
use escena::{Capa, Contenido, Escena, Foto};
use std::{
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver},
};
use trazo::Trazo;

enum Agarre {
    Pincel,
    Mover,
    Pan,
    Nodo(usize, usize),
}
type Muestra = Receiver<(u64, Result<Foto, String>)>;
pub struct Taller {
    obra: Escena,
    indice: usize,
    archivo: Option<PathBuf>,
    guardado: Option<Escena>,
    atras: Vec<(Escena, usize)>,
    adelante: Vec<(Escena, usize)>,
    editando: bool,
    nota: String,
    original: Option<std::sync::Arc<Foto>>,
    tex_original: Option<egui::TextureHandle>,
    divisor: f32,
    dividiendo: bool,
    mano: bool,
    solo: bool,
    escala_fisica: f32,
    sin_efectos: bool,
    interaccion: lienzo::EstadoLienzo,
    panel: panel::Panel,
    cambios: u64,
    pub(crate) marco: egui::Rect,
    zoom: f32,
    pan: Vec2,
    pluma: bool,
    retocar: bool,
    documento: u64,
    punto: Option<usize>,
    agarre: Option<Agarre>,
    revision: u64,
    vista: Option<egui::TextureHandle>,
    dibujada: u64,
    proceso: Option<Muestra>,
    ajuste: Option<ornamento::Pendiente>,
    ultima_escala: f32,
    comparar: bool,
    ver_guias: bool,
    ancho: usize,
    alto: usize,
    exportacion: f32,
}

impl Taller {
    pub fn abrir(doc: Option<&crate::trabajo::Documento>) -> Result<Self, String> {
        let obra = if let Some(d) = doc {
            Escena::desde(Capa::foto(d)?)
        } else {
            Escena::ejemplo()
        };
        Ok(Self {
            guardado: Some(obra.clone()),
            ancho: obra.w,
            alto: obra.h,
            indice: 0,
            archivo: None,
            atras: vec![],
            adelante: vec![],
            editando: false,
            nota: "Arrastra la capa para moverla. Rueda para ampliar y espacio para desplazar."
                .into(),
            original: obra.capas.first().and_then(|c| {
                if let Contenido::Foto(im) = &c.arte {
                    Some(im.clone())
                } else {
                    None
                }
            }),
            tex_original: None,
            divisor: 0.5,
            dividiendo: false,
            mano: false,
            solo: false,
            escala_fisica: 1.,
            sin_efectos: false,
            interaccion: Default::default(),
            panel: Default::default(),
            cambios: 0,
            obra,
            marco: egui::Rect::NOTHING,
            zoom: 1.,
            pan: Vec2::ZERO,
            pluma: false,
            retocar: false,
            documento: 0,
            punto: None,
            agarre: None,
            revision: 1,
            vista: None,
            dibujada: 0,
            proceso: None,
            ajuste: None,
            ultima_escala: 0.,
            comparar: false,
            ver_guias: true,
            exportacion: 1.,
        })
    }
    fn seleccionar(&mut self, i: usize) {
        self.mano = false;
        self.retocar = false;
        self.indice = i.min(self.obra.capas.len().saturating_sub(1));
        self.punto = None;
        self.agarre = None;
        self.pluma = matches!(
            self.obra.capas.get(self.indice).map(|c| &c.arte),
            Some(Contenido::Pluma(_))
        );
    }
    fn agregar(&mut self, c: Capa) {
        if self.obra.capas.len() >= 64 {
            self.nota = "Se alcanzó el máximo de 64 capas.".into();
            return;
        }
        self.obra.capas.push(c);
        if let Err(e) = self.obra.validar() {
            self.obra.capas.pop();
            self.nota = e;
            return;
        }
        self.seleccionar(self.obra.capas.len() - 1);
        self.nota = if self.pluma {
            "Toca el lienzo para añadir puntos. Arrastra para dibujar una curva."
        } else {
            "Capa añadida. Edita sus propiedades a la derecha."
        }
        .into();
    }
    fn decoracion(&mut self, trama: bool) {
        let (w, h) = (self.obra.w, self.obra.h);
        let a = if trama {
            Adorno::trama()
        } else {
            Adorno::default()
        };
        let lado = (w.min(h) as f32 * 0.78).max(1.);
        let (an, al) = if trama {
            (w as f32, h as f32)
        } else {
            (lado, lado)
        };
        self.agregar(Capa::nueva(a.nombre(), Contenido::Adorno(a), an, al, w, h));
    }
    fn insertar(&mut self, ruta: &Path) {
        match Capa::importar(ruta) {
            Ok(mut c) => {
                let (w, h) = (self.obra.w as f32, self.obra.h as f32);
                c.geo.x = w / 2.;
                c.geo.y = h / 2.;
                c.geo.escala = (w / c.geo.ancho).min(h / c.geo.alto).min(1.);
                self.agregar(c);
            }
            Err(e) => self.nota = e,
        }
    }
    fn reemplazar(&mut self, s: Escena, ruta: Option<PathBuf>) {
        self.ancho = s.w;
        self.alto = s.h;
        self.original = None;
        self.tex_original = None;
        self.interaccion = Default::default();
        self.obra = s;
        self.documento += 1;
        self.proceso = None;
        self.ajuste = None;
        self.archivo = ruta;
        self.guardado = Some(self.obra.clone());
        self.seleccionar(self.obra.capas.len().saturating_sub(1));
        self.zoom = 1.;
        self.pan = Vec2::ZERO;
        self.atras.clear();
        self.adelante.clear();
        self.vista = None;
        self.editando = false;
        self.comparar = false;
        self.revision += 1;
    }
    fn cambio(&self) -> bool {
        self.guardado.as_ref() != Some(&self.obra)
    }
    fn volver(&mut self, rehacer: bool) {
        let (desde, hacia) = if rehacer {
            (&mut self.adelante, &mut self.atras)
        } else {
            (&mut self.atras, &mut self.adelante)
        };
        if let Some((s, i)) = desde.pop() {
            hacia.push((std::mem::replace(&mut self.obra, s), self.indice));
            self.seleccionar(i);
            self.cambios += 1;
            self.revision += 1;
            self.editando = false;
            self.nota = if rehacer {
                "Cambio recuperado."
            } else {
                "Cambio deshecho."
            }
            .into();
        }
    }
    fn registrar(&mut self, prev: Escena, i: usize, continuo: bool) {
        if prev != self.obra {
            if !self.editando {
                if self.atras.len() >= 48 {
                    self.atras.remove(0);
                }
                self.atras.push((prev, i));
                self.adelante.clear();
            }
            self.editando = continuo;
            self.cambios += 1;
            self.revision += 1;
        }
        if !continuo {
            self.editando = false;
        }
    }
}

#[cfg(test)]
mod pruebas;

/// Recorrido de integración sobre un original local, sin abrir ventanas.
pub fn comprobar(entrada: &Path, destino: &Path) -> Result<(), String> {
    let f = Capa::importar(entrada)?;
    let foto = if let Contenido::Foto(r) = &f.arte {
        r.clone()
    } else {
        return Err("Se requiere una foto o ilustración raster".into());
    };
    let mut s = Escena::desde(f);
    let original = s.render(1.)?;
    if original.rgba != foto.rgba {
        return Err("El render neutro cambió el original.".into());
    }
    let (w, h) = (s.w, s.h);
    let lado = w.min(h) as f32 * 0.65;
    let mut arte = Capa::nueva(
        "Flor",
        Contenido::Adorno(Adorno::default()),
        lado,
        lado,
        w,
        h,
    );
    arte.geo.giro = 22.5;
    arte.fx.sombra.activa = true;
    arte.fx.modo = efectos::Modo::Multiplicar;
    arte.fx.opacidad = 0.72;
    s.capas.push(arte);
    let mut c = Capa::nueva(
        "Trama",
        Contenido::Adorno(Adorno::trama()),
        w as f32,
        h as f32,
        w,
        h,
    );
    c.fx.opacidad = 0.24;
    c.fx.modo = efectos::Modo::LuzSuave;
    s.capas.push(c);
    let svg = s.svg()?;
    s.capas[0].geo.perspectiva_x = 0.075;
    s.capas[0].fx.exposicion = 0.12;
    s.capas[0].fx.desgaste = 0.24;
    s.capas[0].fx.nitidez = 0.15;
    s.capas[0].pincel.comenzar([w as f32 * 0.4, h as f32 * 0.5]);
    s.capas[0]
        .pincel
        .continuar([w as f32 * 0.6, h as f32 * 0.5]);
    let editada = s.render(1.)?;
    if editada.rgba == original.rgba {
        return Err("La composición no cambió".into());
    }
    std::fs::create_dir(destino).map_err(|e| e.to_string())?;
    let archivo = destino.join("Composición.taller");
    s.guardar(&archivo)?;
    let vuelta = Escena::abrir(&archivo)?;
    let final_ = vuelta.render(1.)?;
    if s != vuelta || final_ != editada || svg != vuelta.svg()? {
        return Err("Error en la reapertura".into());
    }
    escena::escribir(&destino.join("Vectores.svg"), svg.as_bytes())?;
    let b = crate::trabajo::png_rgba(w, h, &editada.rgba)?;
    let salida = image::load_from_memory(&b)
        .map_err(|e| e.to_string())?
        .into_rgba8();
    if salida.as_raw() != &editada.rgba {
        return Err("PNG alterado".into());
    }
    escena::escribir(&destino.join("Composición.png"), &b)?;
    escena::escribir(&destino.join("control.json"),serde_json::json!({"ancho":w,"alto":h,"capas":s.capas.len(),"original_intacto":true,"diferencias_al_reabrir":0,"svg_estable":true,"png_verificado":true}).to_string().as_bytes())
}
