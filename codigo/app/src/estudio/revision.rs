//! Revisión en coordenadas del documento. Los rectángulos solo se dibujan
//! sobre la vista y nunca se guardan como piezas de la ilustración.
use super::{Color32, Estudio, Rect, Stroke, StrokeKind, Vista, egui};
use crate::zonas::{self, Cuenta, Informe};

type Zona = [f64; 4];

#[derive(Clone, Copy, PartialEq)]
#[derive(serde::Serialize,serde::Deserialize)]
enum Tipo {
    Proteger,
    Autorizar,
}
const PROTEGER: Color32 = Color32::from_rgb(230, 77, 95);
const PERMITIR: Color32 = Color32::from_rgb(10, 177, 151);
const FUERA: Color32 = Color32::from_rgb(227, 151, 26);

#[derive(Default)]
#[derive(serde::Serialize,serde::Deserialize)]
#[serde(default)]
pub(super) struct Revision {
    pub(super) abierta: bool,
    #[serde(skip)]
    modo: Option<Tipo>,
    #[serde(skip)]
    arrastre: Option<Zona>,
    manuales: Vec<(Tipo, Zona)>,
    solo_manual: bool,
    #[serde(skip)]
    automaticas: Vec<Zona>,
    #[serde(skip)]
    datos: Option<Informe>,
    #[serde(skip)]
    error: Option<String>,
    #[serde(skip)]
    pub(super) pendiente: bool,
}

impl Revision {
    pub(super) fn cancelar_trazo(&mut self) {
        self.arrastre = None;
        self.modo = None;
    }
    pub(super) fn marcando(&self) -> bool {
        self.modo.is_some()
    }
    fn limites(&self, mut permitidas: Vec<Zona>) -> (Vec<Zona>, Vec<Zona>) {
        let mut protegidas = Vec::new();
        for &(tipo, rect) in &self.manuales {
            if tipo == Tipo::Proteger {
                protegidas.push(rect);
            } else {
                permitidas.push(rect);
            }
        }
        (permitidas, protegidas)
    }
}
fn dato(ui: &mut egui::Ui, nombre: &str, c: &Cuenta, color: Color32) {
    let txt = format!("{nombre}  {} px  ·  Δ {}", crate::app::miles(c.n), c.maximo);
    let color = if c.n > 0 {
        color
    } else {
        ui.visuals().weak_text_color()
    };
    ui.colored_label(color, txt).on_hover_text(format!(
        "Máximo cambio por canal de 0 a 255. Media de los máximos por píxel cambiado {:.2}",
        c.media()
    ));
}

impl Vista {
    pub fn revision_zonas(&self) -> Option<&Informe> {
        self.revision.datos.as_ref()
    }
    pub(crate) fn zonas_exportacion(&self, est: Option<&Estudio>) -> (Vec<Zona>, Vec<Zona>) {
        let auto = if self.revision.solo_manual {
            vec![]
        } else {
            est.map_or_else(Vec::new, Estudio::zonas_editadas)
        };
        self.revision.limites(auto)
    }
    pub(super) fn boton_zonas(&mut self, ui: &mut egui::Ui) {
        let rev = &mut self.revision;
        if ui
            .selectable_label(rev.abierta, "Zonas")
            .on_hover_text("Revisar cambios por píxel y marcar áreas protegidas")
            .clicked()
        {
            rev.abierta = !rev.abierta;
            rev.cancelar_trazo();
            rev.pendiente = true;
        }
    }
    pub(super) fn panel_zonas(&mut self, ui: &mut egui::Ui, est: &mut Estudio) {
        let rev = &mut self.revision;
        if !rev.abierta {
            return;
        }
        ui.separator();
        let mut destino = None;
        ui.horizontal_wrapped(|ui|{
            for (t,nombre,ayuda) in [(Tipo::Proteger,"Proteger","Cualquier cambio aquí genera un aviso, incluso dentro de una zona permitida."),(Tipo::Autorizar,"Autorizar","Permitir cambios dentro del rectángulo.") ] {
                if ui.selectable_label(rev.modo==Some(t),nombre).on_hover_text(ayuda).clicked(){
                    est.terminar_texto();
                    rev.modo=if rev.modo==Some(t){None}else{Some(t)}; rev.arrastre=None;
                }
            }
            let mut auto=!rev.solo_manual;
            if ui.checkbox(&mut auto, "Incluir objetos editados").on_hover_text("Incluye las cajas de origen y destino de cada objeto. Desactívalo para permitir solo las zonas dibujadas.").changed(){
                rev.solo_manual=!auto;rev.pendiente=true;
            }
            if ui.add_enabled(!rev.manuales.is_empty(),egui::Button::new("Quitar última")).clicked(){
                rev.manuales.pop(); rev.pendiente=true;
            }
            if rev.marcando(){
                ui.label("Arrastra un rectángulo. Esc cancela.");
            } else if !rev.manuales.is_empty(){
                ui.weak(format!("{} zonas manuales",rev.manuales.len()));
            }
        });
        if let Some(e) = &rev.error {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
        if let Some(info) = &rev.datos {
            ui.horizontal_wrapped(|ui| {
                dato(ui, "Previstos", &info.previsto, PERMITIR);
                ui.separator();
                dato(ui, "Fuera de zona", &info.fuera, FUERA);
                ui.separator();
                dato(ui, "Protegidos", &info.protegido, PROTEGER);
                if let Some(p) = info.protegido.primero.or(info.fuera.primero) {
                    if ui
                        .button("Ver cambio")
                        .on_hover_text(format!("Píxel ({}, {})", p[0], p[1]))
                        .clicked()
                    {
                        destino = Some(p);
                    }
                }
            });
        }
        if let Some([x, y]) = destino {
            self.k = self.k.max(8. / self.densidad);
            self.vb = (
                x as f64 + 0.5 - self.lienzo.width() as f64 / (2. * self.k),
                y as f64 + 0.5 - self.lienzo.height() as f64 / (2. * self.k),
            );
            self.comparar(false);
        }
    }
    pub(super) fn gesto_zona(
        &mut self,
        ui: &egui::Ui,
        resp: &egui::Response,
        est: &Estudio,
    ) -> bool {
        let Some(tipo) = self.revision.modo else {
            return false;
        };
        if self.espacio || self.arrastre.is_some() || self.divisor.arrastrando() {
            return false;
        }
        if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            self.revision.cancelar_trazo();
            return true;
        }
        let punto = |p| {
            let (x, y) = self.a_escena(p);
            (x.clamp(0., est.sc.w), y.clamp(0., est.sc.h))
        };
        let (origen, pos, perdio) = ui.input(|i| {
            (
                i.pointer.press_origin(),
                i.pointer.interact_pos(),
                !i.focused,
            )
        });
        if perdio {
            self.revision.arrastre = None;
            return true;
        }
        let mut a = self.revision.arrastre;
        if resp.drag_started_by(egui::PointerButton::Primary)
            && let Some(p) = origen
        {
            let (x, y) = punto(p);
            a = Some([x, y, x, y]);
        }
        if let Some(r) = a.as_mut()
            && let Some(p) = pos
        {
            (r[2], r[3]) = punto(p);
        }
        if resp.drag_stopped_by(egui::PointerButton::Primary) {
            if let Some([x, y, u, v]) = a
                && x != u
                && y != v
            {
                let z = [
                    x.min(u).floor(),
                    y.min(v).floor(),
                    x.max(u).ceil(),
                    y.max(v).ceil(),
                ];
                self.revision.manuales.push((tipo, z));
                self.revision.pendiente = true;
                self.revision.modo = None;
            }
            a = None;
        }
        self.revision.arrastre = a;
        true
    }
    pub(super) fn medir_revision(&mut self, ctx: &egui::Context, est: &Estudio) {
        let r = &mut self.revision;
        let l = &est.lienzo;
        r.pendiente |= !l.cambios.is_empty();
        if !r.abierta || !r.pendiente {
            return;
        }
        r.automaticas = if r.solo_manual {
            vec![]
        } else {
            est.zonas_editadas()
        };
        let (a, b) = r.limites(r.automaticas.clone());
        match zonas::medir(l.original(), &l.px, l.w, l.h, &a, &b) {
            Ok(info) => {
                r.datos = Some(info);
                r.error = None;
            }
            Err(e) => {
                r.error = Some(e);
                r.datos = None;
            }
        }
        r.pendiente = false;
        ctx.request_repaint();
    }
    pub(super) fn pintar_revision(&self, p: &egui::Painter, visible: Rect) {
        let rev = &self.revision;
        if !rev.abierta || !visible.is_positive() {
            return;
        }
        let p = p.with_clip_rect(visible);
        let pintar = |[x, y, u, v]: Zona, c: Color32, velar: bool| {
            let rect = Rect::from_two_pos(self.a_pantalla(x, y), self.a_pantalla(u, v));
            if !rect.intersects(visible) {
                return;
            }
            if velar {
                p.rect_filled(rect, 0, c.gamma_multiply(0.11));
            }
            p.rect_stroke(rect, 0, Stroke::new(1.5, c), StrokeKind::Inside);
        };
        for &rect in &rev.automaticas {
            pintar(rect, PERMITIR, false);
        }
        for tipo in [Tipo::Autorizar, Tipo::Proteger] {
            let c = if tipo == Tipo::Proteger {
                PROTEGER
            } else {
                PERMITIR
            };
            for &(t, r) in &rev.manuales {
                if t == tipo {
                    pintar(r, c, true);
                }
            }
            if rev.modo == Some(tipo)
                && let Some(z) = rev.arrastre
            {
                pintar(z, c, true);
            }
        }
        if let Some(m) = &rev.datos {
            for (punto, c) in [(m.fuera.primero, FUERA), (m.protegido.primero, PROTEGER)] {
                if let Some([x, y]) = punto {
                    let pos = self.a_pantalla(x as f64 + 0.5, y as f64 + 0.5);
                    p.circle_stroke(pos, 7.0, Stroke::new(3.0, Color32::WHITE));
                    p.circle_stroke(pos, 7.0, Stroke::new(1.8, c));
                }
            }
        }
    }
}

impl Vista {
    pub(crate) fn restaurar_revision(&mut self, w:usize, h:usize)->Result<(),String>{
        let ok=(0.00001..=10000.).contains(&self.k) && (0.01..=100.).contains(&self.densidad)
            && self.vb.0.abs()<1e9 && self.vb.1.abs()<1e9
            && self.corte_comparacion().is_none_or(|v| (0.0..=1.0).contains(&v))
            && self.revision.manuales.iter().all(|(_, [x,y,u,v])| *x>=0.0 && *y>=0.0 && x<u && y<v && *u<=w as f64 && *v<=h as f64);
        if !ok{return Err("La vista o las áreas de revisión no son válidas.".into());}
        self.revision.pendiente=true;
        self.validar_lupa(w,h)
    }
}
