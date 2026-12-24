mod catalogo;
mod proyecto;
use catalogo::Catalogo;
use super::textura;
use crate::{
    nativa::{self, Cambio, Cambios, Objeto},
    trabajo::{self, Documento},
};
use eframe::egui;
use std::{
    sync::{Arc, mpsc},
    time::Duration,
};

/// Intervalos semiabiertos en la cuadrícula original, incluso si el adaptador
/// tuvo que reducir la textura mostrada.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Zona(usize, usize, usize, usize);

impl Zona {
    fn abarcar(original: &[u8], copia: &[u8], w: usize) -> Option<Self> {
        let mut z = Self(w, usize::MAX, 0, 0);
        for (y, (a, b)) in original
            .chunks_exact(4 * w)
            .zip(copia.chunks_exact(4 * w))
            .enumerate()
        {
            if a == b {
                continue;
            }
            let mut fila = a
                .chunks_exact(4)
                .zip(b.chunks_exact(4))
                .enumerate()
                .filter(|(_, (p, q))| p != q);
            if let Some((x, _)) = fila.next() {
                z.0 = z.0.min(x);
                z.1 = z.1.min(y);
                z.2 = z.2.max(fila.next_back().map_or(x, |(xf, _)| xf) + 1);
                z.3 = y + 1;
            }
        }
        (z.3 != 0).then_some(z)
    }
    fn contiene(self, z: Self) -> bool {
        self.0 <= z.0 && self.1 <= z.1 && self.2 >= z.2 && self.3 >= z.3
    }
    fn de_arrastre(rect: egui::Rect, pix: egui::Vec2, a: egui::Pos2, b: egui::Pos2) -> Self {
        let p =
            |pos: egui::Pos2| ((pos - rect.min) / rect.size() * pix).clamp(egui::Vec2::ZERO, pix);
        let (a, b) = (p(a), p(b));
        Self(
            a.x.min(b.x).floor() as usize,
            a.y.min(b.y).floor() as usize,
            a.x.max(b.x).ceil() as usize,
            a.y.max(b.y).ceil() as usize,
        )
    }
}

struct Vista {
    pixeles:Vec<u8>,
    datos: Vec<u8>,
    dibujo: egui::TextureHandle,
    mapa: egui::TextureHandle,
    distintos: usize,
    caja: Option<Zona>,
    cambios: Cambios,
}
enum Preparado {
    Objetos(Vec<Objeto>),
    Lote(String),
    Tabla(trabajo::TablaLotes),
    Vista(Vec<u8>, Vec<u8>, Vec<u8>, usize, Option<Zona>),
}
type Paso = Vec<(usize, Option<Cambio>)>;

pub(super) struct Editor {
    doc: Arc<Documento>,
    particion: Option<Arc<[u32]>>,
    catalogo: Catalogo,
    historial: Vec<Paso>,
    futuro: Vec<Paso>,
    peticion: Option<bool>,
    restaurar_vista: Option<usize>,
    indices: Vec<usize>,
    objetos: Vec<Objeto>,
    seleccion: usize,
    cambios: Cambios,
    vista: Option<Vista>,
    rx: Option<mpsc::Receiver<Result<Preparado, String>>>,
    aviso: String,
    mostrar: usize,
    zoom: usize,
    filtro: String,
    confirmar: bool,
    guardado: bool,
    limitar: bool,
    zona: Option<Zona>,
}
impl Editor {
    pub(super) fn zonas(doc:Arc<Documento>,mapa:Arc<[u32]>) -> Self {
        let mut e=Self::abrir(doc);
        e.particion=Some(mapa);
        e
    }
    pub(super) fn resultado_actual(&self)->Option<&[u8]>{
        self.vista.as_ref().filter(|v|self.rx.is_none()&&v.cambios==self.cambios).map(|v|v.pixeles.as_slice())
    }
    pub(super) fn es_zonas(&self) -> bool { self.particion.is_some() }

    fn base(doc: Arc<Documento>) -> Self {
        Self {
            doc,
            particion: None,
            catalogo: Catalogo::default(),
            historial: Vec::new(),
            futuro: Vec::new(),
            peticion: None,
            restaurar_vista: None,
            indices: Vec::new(),
            objetos: Vec::new(),
            seleccion: 0,
            cambios: Cambios::new(),
            vista: None,
            rx: None,
            aviso: String::new(),
            mostrar: 0,
            zoom: 0,
            filtro: String::new(),
            confirmar: false,
            guardado: false,
            limitar: false,
            zona: None,
        }
    }
    pub(super) fn abrir(doc: Arc<Documento>) -> Self {
        let mut e = Self::base(doc.clone());
        e.lanzar(move || {
            doc.nativa
                .as_ref()
                .unwrap()
                .objetos()
                .map(Preparado::Objetos)
        });
        e
    }
    fn lanzar(&mut self, f: impl FnOnce() -> Result<Preparado, String> + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let r = recrear_nucleo::entrada::atrapar(f).unwrap_or_else(|_| {
                Err("No se pudo procesar la copia. El original se conserva.".into())
            });
            let _ = tx.send(r);
        });
    }
    fn previsualizar(&mut self, doc: Arc<Documento>) {
        let cambios = self.catalogo.aplicar(&self.cambios, self.catalogo.fila);
        self.aviso.clear();
        self.lanzar(move || {
            let (datos, re) = catalogo::comprobar(&doc, &cambios)?;
            let (mapa, n) = trabajo::diferencias(&doc.im.rgba, &re.im.rgba);
            let caja = Zona::abarcar(&doc.im.rgba, &re.im.rgba, doc.im.w);
            Ok(Preparado::Vista(datos, re.im.rgba, mapa, n, caja))
        });
    }
    fn recibir(&mut self, ctx: &egui::Context, doc: &Documento) {
        let Some(rx) = &self.rx else { return };
        let resultado = match rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(50));
                return;
            }
            Err(_) => Err("Se interrumpió la preparación.".into()),
        };
        self.rx = None;
        match resultado {
            Ok(Preparado::Lote(aviso)) => self.aviso = aviso,
            Ok(Preparado::Tabla(t)) => {
                self.aviso = self.catalogo.cargar(t);
                self.invalidar_catalogo();
            }
            Ok(Preparado::Objetos(lista)) => {
                self.objetos = lista;
                if self.es_zonas() {
                    self.indices=self.objetos.iter().enumerate().filter_map(|(i,o)|
                        (o.clase=="g").then_some(i)).collect();
                }
                if self.objetos.is_empty() {
                    self.aviso="Sin objetos compatibles. Vuelve para usar la reconstrucción desde la imagen.".into()
                }
            }
            Ok(Preparado::Vista(datos, rgba, dif, distintos, caja)) => {
                self.vista = Some(Vista {
                      pixeles:rgba.clone(), datos,
                    dibujo: textura(ctx, "edición", doc.im.w, doc.im.h, &rgba),
                    mapa: textura(ctx, "cambio", doc.im.w, doc.im.h, &dif),
                    distintos,
                    caja,
                    cambios: self.cambios.clone(),
                });
                self.mostrar = self.restaurar_vista.take().unwrap_or(1);
                if distintos == 0 {
                    self.aviso="Sin diferencias visibles a esta resolución. Revisa las referencias y los recortes.".into()
                }
            }
            Err(e) => self.aviso = e,
        }
    }
    fn cambiar(&mut self, i: usize, c: Cambio) {
        self.cambiar_grupo(&[i], c);
    }
    fn cambiar_grupo(&mut self, grupo: &[usize], c: Cambio) {
        let nuevo = (c != Cambio::default()).then_some(c);
        let mut paso = Vec::new();
        for &i in grupo {
            if self.cambios.get(&i) != nuevo.as_ref() {
                paso.push((i, nuevo.clone()));
            }
        }
        if paso.is_empty() {
            return;
        }
        self.intercambiar(&mut paso);
        self.futuro.clear();
        self.historial.push(paso);
        if self.historial.len() > 100 {
            self.historial.remove(0);
        }
    }
    fn navegar(&mut self, rehacer: bool) {
        let paso = if rehacer { self.futuro.pop() } else { self.historial.pop() };
        if let Some(mut paso) = paso {
            self.intercambiar(&mut paso);
            if rehacer { self.historial.push(paso); } else { self.futuro.push(paso); }
        }
    }
    fn intercambiar(&mut self, paso: &mut Paso) {
        for (i, c) in paso {
            *c = match c.take() {
                Some(c) => self.cambios.insert(*i, c),
                None => self.cambios.remove(i),
            };
        }
        self.guardado = false;
        self.mostrar = 0;
        self.vista = None;
        self.aviso.clear();
    }
    fn inspector(&mut self, ui: &mut egui::Ui, doc: &Arc<Documento>) {
        let src = doc.nativa.as_ref().unwrap();
        ui.heading("Edición directa");
        ui.horizontal_wrapped(|ui| {
            if ui.button("Guardar proyecto").clicked() {
                self.peticion = Some(true);
            }
            if ui.button("Abrir proyecto").clicked() {
                self.peticion = Some(false);
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui.add_enabled(!self.historial.is_empty(), egui::Button::new("Deshacer")).clicked() {
                self.navegar(false);
            }
            if ui.add_enabled(!self.futuro.is_empty(), egui::Button::new("Rehacer")).clicked() {
                self.navegar(true);
            }
        });
        ui.label(format!(
            "{} · Página {} de {}",
            src.extension().to_uppercase(),
            doc.pagina + 1,
            doc.paginas
        ));
        ui.weak(format!("{} objetos compatibles", self.objetos.len()));
        ui.add(
            egui::TextEdit::singleline(&mut self.filtro)
                .hint_text("Filtrar por texto o identificador"),
        );
        let filtro = self.filtro.to_lowercase();
        let candidatos:Box<dyn Iterator<Item=usize>+'_>=if self.es_zonas(){
            Box::new(self.indices.iter().copied())
        } else {Box::new(0..self.objetos.len())};
        let ids: Vec<_> = candidatos
            .filter(|&i| {
                let o=&self.objetos[i];
                filtro.is_empty()
                    || o.id.to_lowercase().contains(&filtro)
                    || o.clase.to_lowercase().contains(&filtro)
                    || o.texto
                        .as_ref()
                        .is_some_and(|t| t.to_lowercase().contains(&filtro))
            })
            .collect();
        egui::ScrollArea::vertical()
            .id_salt("objetos")
            .max_height(185.)
            .show_rows(ui, 24., ids.len(), |ui, rango| {
                for &i in &ids[rango] {
                    let o = &self.objetos[i];
                    let marca = if self.cambios.contains_key(&i) {
                        "• "
                    } else {
                        ""
                    };
                    let titulo = format!(
                        "{marca}{}  {}",
                        o.clase,
                        o.texto.as_deref().unwrap_or(&o.id)
                    );
                    if ui
                        .add(
                            egui::Button::selectable(
                                self.seleccion == i,
                                egui::RichText::new(titulo.chars().take(80).collect::<String>()),
                            )
                            .truncate(),
                        )
                        .on_hover_text(&o.id)
                        .clicked()
                    {
                        self.seleccion = i;
                    }
                }
            });
        let i = self.seleccion;
        let Some(o) = self.objetos.get(i) else { return };
        ui.separator();
        ui.strong(format!("{} · {}", o.clase, o.id));
        if let Some(s) = &o.fuente {
            ui.label(format!("Fuente declarada · {s}"));
        }
        if let Some(s) = &o.referencia {
            ui.label(format!("Instancia de #{s}"));
        }
        let mut c = self.cambios.get(&i).cloned().unwrap_or_default();
        let mut cambio = false;
        if let Some(t) = &o.texto {
            ui.label("Texto");
            let mut valor = c.texto.clone().unwrap_or_else(|| t.clone());
            if ui
                .text_edit_singleline(&mut valor)
                .accessible_name("Contenido del tramo")
                .changed()
            {
                c.texto = (&valor != t).then_some(valor);
                cambio = true
            }
        }
        if src.tipo == crate::formatos::Tipo::Svg && o.clase != "tspan" {
            ui.label("Desplazamiento en el grupo local");
            ui.horizontal(|ui| {
                cambio |= ui
                    .add(egui::DragValue::new(&mut c.dx).speed(0.1).prefix("X  "))
                    .changed();
                cambio |= ui
                    .add(egui::DragValue::new(&mut c.dy).speed(0.1).prefix("Y  "))
                    .changed();
            });
        }
        if cambio {
            self.cambiar(i, c)
        }
        let grupo = nativa::vinculados(&self.objetos, i);
        if grupo.len() > 1 && self.cambios.contains_key(&i) {
            if ui.button(format!("Aplicar desplazamiento a {} instancias",grupo.len()))
                .on_hover_text("Usa los mismos valores X e Y en cada grupo local. Puedes restaurar una instancia por separado.").clicked() {
                let delta=self.cambios[&i].clone();
                self.cambiar_grupo(&grupo, delta);
            }
        }
        if ui
            .add_enabled(
                self.cambios.contains_key(&i),
                egui::Button::new("Restaurar objeto"),
            )
            .clicked()
        {
            self.cambiar(i, Cambio::default())
        }
        ui.separator();
        self.panel_catalogo(ui);
        if self.rx.is_some() {
            return;
        }
        let vinculado = self.catalogo.vinculado();
        if ui
            .add_enabled(
                !self.cambios.is_empty() || vinculado,
                egui::Button::new(if vinculado { "Previsualizar fila" } else { "Comprobar cambios" }),
            )
            .clicked()
        {
            self.previsualizar(doc.clone())
        }
        if let Some(v) = &self.vista {
            ui.label(format!(
                "{} píxeles distintos en la página",
                super::miles(v.distintos)
            ));
            let permite = !self.limitar
                || self
                    .zona
                    .is_some_and(|z| v.caja.is_some_and(|c| z.contiene(c)));
            if self.limitar {
                if permite {
                    ui.label("Zona comprobada. Cero cambios visibles fuera a esta resolución.");
                } else if self.zona.is_some() && v.caja.is_some() {
                    ui.colored_label(
                        ui.visuals().error_fg_color,
                        "Hay cambios fuera de la zona permitida. Guardado bloqueado.",
                    );
                }
            }
            if ui
                .add_enabled(
                    permite && v.cambios == self.cambios,
                    egui::Button::new("Guardar copia editada"),
                )
                .clicked()
            {
                let ext = src.extension();
                let stem = std::path::Path::new(&doc.nombre)
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy();
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter(ext, [ext].as_slice())
                    .set_file_name(format!("{stem}-copia-editada.{ext}"))
                    .save_file()
                {
                    match nativa::guardar_copia(&path, &v.datos) {
                        Ok(()) => {
                            self.aviso = format!("Copia guardada en {}", path.display());
                            self.guardado = self.catalogo.tabla.is_none()
                        }
                        Err(e) => self.aviso = e,
                    }
                }
            }
        }
        ui.weak("Se conserva el documento completo, incluidos sus recursos. Revisa la copia antes de compartirla.");
    }

    pub(super) fn ui(
        &mut self,
        ui: &mut egui::Ui,
        doc: Arc<Documento>,
        original: &egui::TextureHandle,
    ) -> bool {
        let doc = if self.es_zonas() { self.doc.clone() } else { doc };
        self.recibir(ui.ctx(), &doc);
        let mut volver = false;
        egui::Panel::right("directa")
            .default_size(320.)
            .resizable(true)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.add_space(10.);
                    ui.add_enabled_ui(self.rx.is_none(), |ui| self.inspector(ui, &doc));
                    if self.rx.is_some() {
                        ui.spinner();
                    }
                    if !self.aviso.is_empty() {
                        ui.label(&self.aviso);
                    }
                    ui.separator();
                    if ui.add_enabled(self.rx.is_none(), egui::Button::new("Volver al original")).clicked() {
                        if (self.cambios.is_empty() && self.catalogo.tabla.is_none()) || self.guardado {
                            volver = true
                        } else {
                            self.confirmar = true
                        }
                    }
                    if self.confirmar {
                        if ui.add_enabled(self.rx.is_none(), egui::Button::new("Descartar cambios y volver")).clicked() {
                            volver = true
                        }
                        if ui.button("Seguir editando").clicked() {
                            self.confirmar = false
                        }
                    }
                });
            });
        egui::CentralPanel::default().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.mostrar, 0, "Original");
                ui.add_enabled_ui(self.vista.is_some(), |ui| {
                    ui.selectable_value(&mut self.mostrar, 1, "Copia");
                    ui.selectable_value(&mut self.mostrar, 2, "Diferencias");
                });
                ui.separator();
                for (z, t) in [(0, "Ajustar"), (1, "1×"), (4, "4×")] {
                    ui.selectable_value(&mut self.zoom, z, t);
                }
                ui.checkbox(&mut self.limitar,"Limitar cambios a una zona");
            });
            if self.limitar {
                ui.weak("Arrastra un rectángulo en la página. Cualquier cambio visible fuera bloqueará la copia.");
            } else if self.es_zonas() && self.mostrar==0 {
                ui.weak("Haz clic en la imagen para seleccionar una zona. Ajusta el desplazamiento en el panel derecho.");
            }
            let t = match (&self.vista, self.mostrar) {
                (Some(v), 1) => &v.dibujo,
                (Some(v), 2) => &v.mapa,
                _ => original,
            };
            let tam = egui::vec2(doc.im.w as f32,doc.im.h as f32);
            let k = if self.zoom == 0 {
                (ui.available_width() / tam.x)
                    .min(ui.available_height() / tam.y)
                    .max(0.001)
            } else {
                self.zoom as f32
            };
            egui::ScrollArea::both().show(ui, |ui| {
                let img=egui::Image::new((t.id(),tam*k));
                if !self.limitar {
                    if let Some(mapa)=self.particion.as_ref().filter(|_|self.mostrar==0) {
                        let r=ui.add(img.sense(egui::Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand);
                        if r.clicked() && let Some(p)=r.interact_pointer_pos(){
                            let q=(p-r.rect.min)/r.rect.size()*tam;
                            let x=(q.x as usize).min(doc.im.w-1);
                            let y=(q.y as usize).min(doc.im.h-1);
                            if let Some(&i)=self.indices.get((mapa[y*doc.im.w+x] as usize).wrapping_sub(1)){
                                self.seleccion=i;
                                self.filtro.clear();
                            }
                        }
                    }else{ui.add(img);}
                    return;
                }
                let r=ui.add(img.sense(egui::Sense::drag())).on_hover_cursor(egui::CursorIcon::Crosshair);
                if r.dragged() || r.drag_stopped() {
                    if let (Some(a),Some(b))=(ui.input(|i|i.pointer.press_origin()),r.interact_pointer_pos()){
                        self.zona=Some(Zona::de_arrastre(r.rect,tam,a,b));
                    }
                }
                if let Some(Zona(l,t,rgt,b))=self.zona{
                    let p=|x,y|r.rect.min+egui::vec2(x as f32,y as f32)/tam*r.rect.size();
                    ui.painter().rect_stroke(egui::Rect::from_min_max(p(l,t),p(rgt,b)),0.,
                        egui::Stroke::new(2., egui::Color32::from_rgb(0,156,122)),egui::StrokeKind::Outside);
                }
            });
        });
        volver
    }
}
