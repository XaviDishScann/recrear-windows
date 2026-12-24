//! Revisión guiada. La referencia se evalúa después de la segmentación.
use super::*;
use crate::capas::{
    CuentaInterior,
    uniones::{self, Union},
};
use std::time::Instant;

#[derive(Default, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub(super) struct Guia {
    pub(super) uniones: Vec<Union>,
    pub(super) indice: usize,
    pub(super) centrar: bool,
    pub(super) nombre: String,
    pub(super) inicial: Option<CuentaInterior>,
    pub(super) actual: Option<CuentaInterior>,
    pub(super) previa: Option<CuentaInterior>,
    pub(super) correcciones: u64,
    pub(super) ms: u64,
    pub(super) area: usize,
    #[serde(skip)]
    pub(super) referencia: Option<Arc<[u8]>>,
    #[serde(skip)]
    pub(super) crono: bool,
    #[serde(skip)]
    instante: Option<Instant>,
    #[serde(skip)]
    pub(super) solicitar_vista: bool,
    #[serde(skip)]
    pub(super) aceptar: bool,
    #[serde(skip)]
    autoriza_retroceso: bool,
}
impl Guia {
    // Comparar las fracciones exactas antes de redondearlas para la pantalla.
    pub(super) fn retroceso(&self) -> bool {
        let (Some(a), Some(b)) = (self.actual, self.previa) else {
            return false;
        };
        let d = |c: CuentaInterior| 2 * c.tp as u128 + c.fp as u128 + c.fn_ as u128;
        if d(a) == 0 {
            return b.fp > 0;
        }
        if d(b) == 0 {
            return false;
        }
        (a.tp as u128) * d(b) > (b.tp as u128) * d(a)
    }
    pub(super) fn permite_aplicar(&self) -> bool {
        self.referencia.is_none()
            || (self.actual.is_some()
                && self.previa.is_some()
                && (!self.retroceso() || self.autoriza_retroceso))
    }
    pub(super) fn validar(&self, p: &Plano) -> bool {
        let n = p.w * p.h;
        let valida = |c: CuentaInterior| {
            c.tp <= 2 * n as u64 && c.fp <= 2 * n as u64 && c.fn_ <= 2 * n as u64
        };
        self.uniones.len() <= 40
            && self.indice < self.uniones.len().max(1)
            && self.uniones.iter().all(|u| {
                u.x < p.w
                    && u.y < p.h
                    && u.activa != u.otra
                    && u.activa < p.capas.len()
                    && u.otra < p.capas.len()
                    && u.desacuerdos <= u.contactos
            })
            && self.referencia.as_ref().is_none_or(|m| {
                m.len() == n && m.iter().all(|&x| x <= 15 && x & 3 != 2 && (x >> 2) != 2)
            })
            && [self.inicial, self.actual, self.previa]
                .into_iter()
                .flatten()
                .all(valida)
    }
    pub(super) fn limpiar_uniones(&mut self) {
        self.uniones.clear();
        self.indice = 0;
        self.centrar = false;
        self.crono = false;
        self.instante = None;
        self.previa = None;
        self.actual = None;
    }
    pub(super) fn evaluar(&mut self, p: &Plano, previa: bool) {
        let Some(r) = &self.referencia else { return };
        let v = CuentaInterior::medir(r, &p.propietarios(None), p.w);
        if previa {
            self.autoriza_retroceso = false;
            self.previa = Some(v);
        } else {
            self.actual = Some(v);
            self.previa = None;
        }
    }
    fn tiempo(&mut self, ctx: &egui::Context, libre: bool) {
        let activo = self.crono && libre && ctx.input(|i| i.focused);
        if let Some(t) = self.instante.take()
            && activo
        {
            self.ms = self.ms.saturating_add(t.elapsed().as_millis() as u64);
        }
        if activo {
            self.instante = Some(Instant::now());
            ctx.request_repaint_after(Duration::from_millis(200));
        }
    }
}

impl Editor {
    pub(super) fn seleccionar_union(&mut self, k: usize) {
        let Some(u) = self.guia.uniones.get(k) else {
            return;
        };
        self.activa = u.activa;
        self.otra = u.otra;
        self.guia.indice = k;
        self.guia.centrar = true;
        self.guia.crono = true;
        self.modo = 4;
        self.marca = 1;
        self.solo = false;
        self.limites = true;
        self.ancla = None;
        self.zoom = 4;
        self.extraer = false;
        self.tex = None;
        self.aviso.clear();
    }
    pub(super) fn controles_guia(&mut self, ui: &mut egui::Ui) {
        let libre = self.rx.is_none();
        self.guia.tiempo(ui.ctx(), libre);
        let Some(p) = &self.plano else {
            return;
        };
        if p.capas.len() < 2 {
            return;
        }
        let total = p.w * p.h;
        let libre_guia =
            libre && self.puntos.is_empty() && self.propuesta.is_none() && self.ancla.is_none();
        ui.horizontal_wrapped(|ui|{
            if ui.add_enabled(libre_guia,egui::Button::new("Buscar uniones")).on_hover_text(
                "Compara los bordes de las capas visibles con Regiones y Detalle. Termina o borra los trazos antes de cambiar de unión."
            ).clicked() && let Some(plano)=self.plano.clone(){
                self.tarea("Comparando uniones…",move||uniones::detectar(&plano).map(Resultado::Uniones));
            }
            if let Some(u)=self.guia.uniones.get(self.guia.indice).cloned(){
                let n=self.guia.uniones.len(); let i=self.guia.indice;
                if ui.add_enabled(libre_guia && i>0,egui::Button::new("Anterior")).clicked(){self.seleccionar_union(i-1);}
                if ui.add_enabled(libre_guia,egui::Button::new(format!("Unión {} de {n}",i+1))).on_hover_text("Centrar estas dos capas").clicked(){self.seleccionar_union(i);}
                if ui.add_enabled(libre_guia && i+1<n,egui::Button::new("Siguiente")).clicked(){self.seleccionar_union(i+1);}
                ui.label(format!("{} de {} bordes en desacuerdo",u.desacuerdos,u.contactos))
                  .on_hover_text(format!("Vecindad de ({}, {}) · {} cruces. La discrepancia orienta la revisión. No determina el borde correcto.",u.x,u.y,u.cruces));
            }
            if self.modo==4 || self.guia.correcciones>0{
                ui.separator();
                ui.label(format!("{:.1} s · {} correcciones",self.guia.ms as f64/1000.,self.guia.correcciones))
                    .on_hover_text("Tiempo de revisión con la ventana activa. El cronómetro se pausa durante los cálculos y al reabrir el proyecto. El recuento incluye correcciones deshechas.");
                if ui.add_enabled(libre,egui::Button::new(if self.guia.crono{"Pausar"}else{"Cronometrar"})).clicked(){
                    self.guia.crono=!self.guia.crono;self.guia.instante=None;
                }
            }
        });
        if self.modo == 4 {
            ui.add_enabled_ui(libre && self.rx.is_none(),|ui|ui.horizontal_wrapped(|ui|{
                let verde=Color32::from_rgb(20,185,120);
                let naranja=Color32::from_rgb(243,130,51);
                ui.colored_label(verde,"●");
                ui.selectable_value(&mut self.marca,1,"Primer plano").on_hover_text(format!("Llevar a la capa {}",self.activa+1));
                ui.colored_label(naranja,"●");
                ui.selectable_value(&mut self.marca,2,"Fondo").on_hover_text(format!("Llevar a la capa {}",self.otra+1));
                ui.label(format!("Capas {} / {}",self.activa+1,self.otra+1));
                if self.propuesta.is_none(){
                    ui.add(egui::DragValue::new(&mut self.alcance).range(0..=768).prefix("Alcance ").suffix(" px"));
                    if ui.add_enabled(!self.puntos.is_empty(),egui::Button::new("Vista previa")).clicked(){self.guia.solicitar_vista=true;}
                }else{
                    if ui.add_enabled(self.guia.permite_aplicar(),egui::Button::new("Aplicar corrección")).clicked(){self.guia.aceptar=true;}
                    if ui.button("Descartar propuesta").clicked(){self.propuesta=None;self.tex=None;}
                }
                if ui.add_enabled(!self.puntos.is_empty(),egui::Button::new("Limpiar trazos")).clicked(){
                    self.propuesta=None;self.puntos.clear();self.ultimo=None;self.trazos.clear();self.tex=None;
                }
                let area=self.propuesta.as_ref().map_or(self.guia.area,|p|p.area_calculada);
                if area>0{ui.weak(format!("{} px · {:.4} %",miles(area),100.*area as f64/total as f64)).on_hover_text(
                    "Área del último cálculo de contorno, incluido el margen de contexto. La comprobación de color revisa el lienzo completo."
                );}
            }));
        } else {
            self.guia.crono = false;
        }
        if self.guia.referencia.is_some() {
            if self.guia.actual.is_none()
                && self.ancla.is_none()
                && let Some(p) = &self.plano
            {
                self.guia.evaluar(p, false);
            }
            ui.horizontal_wrapped(|ui|{
                if let Some(c)=self.guia.actual{
                    ui.strong(format!("F1 interior · {}",c.texto())).on_hover_text(format!("{} · {} aciertos, {} añadidos, {} omitidos. Ambos píxeles deben pertenecer a objetos en la referencia. Fondo negro.",self.guia.nombre,c.tp,c.fp,c.fn_));
                }
                if let Some(c)=self.guia.inicial{ui.weak(format!("Inicio {}",c.texto()));}
                if self.propuesta.is_some() && let Some(c)=self.guia.previa{
                    ui.label(format!("Propuesta {}",c.texto()));
                    if let (Some(a),Some(b))=(self.guia.actual.and_then(CuentaInterior::porcentaje),c.porcentaje()){
                        let color=if b>=a{super::super::BIEN}else{ui.visuals().warn_fg_color};
                        ui.colored_label(color,format!("{:+.4} puntos",b-a));
                    }
                }
                if self.propuesta.is_some() && self.guia.retroceso(){
                    ui.colored_label(ui.visuals().warn_fg_color,"Empeora el límite interior");
                    ui.checkbox(&mut self.guia.autoriza_retroceso,"Aceptar retroceso").on_hover_text(
                        "Autoriza únicamente esta propuesta. Puedes descartar y ajustar las marcas."
                    );
                }
                if ui.add_enabled(libre && self.propuesta.is_none(),egui::Button::new("Quitar referencia")).clicked(){
                    self.medicion=None;self.guia.referencia=None;self.guia.inicial=None;
                    self.guia.actual=None;self.guia.previa=None;self.guia.nombre.clear();
                }
            });
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn no_autorizar_una_perdida_oculta_por_redondeo() {
        let a = CuentaInterior {
            tp: 8_000_000,
            fp: 0,
            fn_: 0,
        };
        let b = CuentaInterior {
            tp: 7_999_999,
            fp: 0,
            fn_: 1,
        };
        let mut guia = Guia {
            actual: Some(a),
            previa: Some(b),
            referencia: Some(vec![0].into()),
            ..Default::default()
        };
        assert!(guia.retroceso());
        assert!(!guia.permite_aplicar());
        guia.autoriza_retroceso = true;
        assert!(guia.permite_aplicar());
        let de_disco: Guia = serde_json::from_slice(&serde_json::to_vec(&guia).unwrap()).unwrap();
        assert!(!de_disco.autoriza_retroceso);
        guia.autoriza_retroceso = false;
        guia.previa = Some(a);
        assert!(guia.permite_aplicar());
        guia.actual = Some(CuentaInterior::default());
        guia.previa = Some(CuentaInterior {
            tp: 0,
            fp: 1,
            fn_: 0,
        });
        assert!(!guia.permite_aplicar());
    }
}
