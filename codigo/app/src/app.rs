//! La ventana de Recrear (interfaz egui).
use crate::trabajo;
use eframe::egui;
use std::sync::mpsc;

#[derive(PartialEq, Clone, Copy, Debug)]
pub enum Vista { Original, Recreacion, Diferencias }

enum Msg { Abierto(Result<trabajo::Documento, String>), Recreado(Result<trabajo::Recreacion, String>) }

pub struct App {
    doc: Option<std::sync::Arc<trabajo::Documento>>,
    pub inicial: Option<std::path::PathBuf>,
    rec: Option<trabajo::Recreacion>,
    vista: Vista,
    planas: bool,
    ocupado: Option<(String, std::time::Instant)>,
    rx: Option<mpsc::Receiver<Msg>>,
    aviso: String,
    texturas: [Option<egui::TextureHandle>; 3],
    distintos: usize,
    zoom: f32,
}

impl Default for App {
    fn default() -> Self {
        App { doc: None, inicial: None, rec: None, vista: Vista::Original, planas: false, ocupado: None, rx: None, aviso: "Abre una imagen PNG o JPG para empezar.".into(), texturas: [None, None, None], distintos: 0, zoom: 0.0 }
    }
}

fn textura(ctx: &egui::Context, nombre: &str, w: usize, h: usize, rgba: &[u8]) -> egui::TextureHandle {
    ctx.load_texture(nombre, egui::ColorImage::from_rgba_unmultiplied([w, h], rgba), egui::TextureOptions::NEAREST)
}

impl App {
    fn en_segundo_plano(&mut self, ctx: &egui::Context, que: &str, f: impl FnOnce() -> Msg + Send + 'static) {
        let (tx, rx) = mpsc::channel(); let c = ctx.clone();
        std::thread::spawn(move || { let _ = tx.send(f()); c.request_repaint(); });
        self.rx = Some(rx); self.ocupado = Some((que.into(), std::time::Instant::now()));
    }

    pub fn abrir_ruta(&mut self, ctx: &egui::Context, ruta: std::path::PathBuf) {
        if self.ocupado.is_some() { return; }
        let n = ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.en_segundo_plano(ctx, &format!("Abriendo «{n}»…"), move || Msg::Abierto(trabajo::abrir(&ruta)));
    }

    fn recrear(&mut self, ctx: &egui::Context, pm: bool) {
        let Some(d2) = self.doc.clone() else { return };
        let m = if self.planas { trabajo::Motor::Planas } else { trabajo::Motor::Fiel };
        self.en_segundo_plano(ctx, if pm { "«Precisión máxima»: afinando contornos y corrigiendo hasta 0 píxeles distintos…" } else { "Recreando…" },
            move || Msg::Recreado(if pm { trabajo::precision_maxima(&d2, &m) } else { trabajo::recrear(&d2, &m) }));
    }

    fn recibir(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.rx else { return };
        let Ok(m) = rx.try_recv() else { return };
        self.rx = None; self.ocupado = None;
        match m {
            Msg::Abierto(Ok(d)) => {
                self.texturas = [Some(textura(ctx, "original", d.im.w, d.im.h, &d.im.rgba)), None, None];
                self.aviso = format!("«{}»: {} × {} px.", d.nombre, d.im.w, d.im.h);
                self.doc = Some(std::sync::Arc::new(d)); self.rec = None; self.vista = Vista::Original; self.zoom = 0.0;
            }
            Msg::Abierto(Err(e)) | Msg::Recreado(Err(e)) => self.aviso = e,
            Msg::Recreado(Ok(r)) => {
                let d = self.doc.as_ref().unwrap();
                let (dif, n) = trabajo::diferencias(&d.im.rgba, &r.pintado);
                self.texturas[1] = Some(textura(ctx, "recreacion", d.im.w, d.im.h, &r.pintado));
                self.texturas[2] = Some(textura(ctx, "diferencias", d.im.w, d.im.h, &dif));
                self.distintos = n;
                self.aviso = format!("{}{} {} tintas, {} piezas, {:.1} s. {}", if r.pm { "«Precisión máxima»: " } else { "" }, r.nota_txt, r.tintas, r.piezas, r.ms as f64 / 1000.0,
                    if n == 0 { "0 píxeles distintos del Original.".to_string() } else { format!("{n} píxeles distintos del Original.") });
                self.rec = Some(r); self.vista = Vista::Recreacion;
            }
        }
    }

    /// Para la prueba: qué dice la barra de estado y si hay un trabajo en marcha.
    pub fn aviso(&self) -> &str { &self.aviso }
    pub fn ocupado(&self) -> bool { self.ocupado.is_some() }
    pub fn recreacion(&self) -> Option<&trabajo::Recreacion> { self.rec.as_ref() }
    pub fn vista(&self) -> Vista { self.vista }
    pub fn distintos(&self) -> usize { self.distintos }
    /// Guardar el SVG en una ruta dada (lo que hace el diálogo «Guardar SVG…» tras elegir el archivo).
    pub fn guardar_svg_en(&mut self, p: &std::path::Path) -> Result<(), String> {
        let Some(r) = &self.rec else { return Err("No hay recreación.".into()) };
        let res = trabajo::guardar(p, &r.svg);
        self.aviso = match &res { Ok(()) => format!("Guardado en «{}».", p.display()), Err(e) => e.clone() };
        res
    }

    /// Guardar el .zip en una ruta dada (lo que hace «Guardar todo (.zip)…» tras elegir el archivo).
    pub fn guardar_zip_en(&mut self, p: &std::path::Path) -> Result<(), String> {
        let (Some(d), Some(r)) = (&self.doc, &self.rec) else { return Err("No hay recreación.".into()) };
        let Some((_, z)) = trabajo::zip(d, r) else { return Err("El .zip se guarda de la recreación, no de «Precisión máxima».".into()) };
        let res = trabajo::guardar(p, &z);
        self.aviso = match &res { Ok(()) => format!("Guardado en «{}».", p.display()), Err(e) => e.clone() };
        res
    }

    fn guardar_zip(&mut self) {
        let (Some(d), Some(_)) = (&self.doc, &self.rec) else { return };
        let nombre = recrear_nucleo::exportar::nombre_zip(&d.nombre);
        if let Some(p) = rfd::FileDialog::new().set_file_name(nombre).add_filter("ZIP", &["zip"]).save_file() { let _ = self.guardar_zip_en(&p); }
    }

    fn guardar_svg(&mut self) {
        let (Some(d), Some(r)) = (&self.doc, &self.rec) else { return };
        let base = std::path::Path::new(&d.nombre).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or("recreacion".into());
        if let Some(p) = rfd::FileDialog::new().set_file_name(format!("{base}-recreacion.svg")).add_filter("SVG", &["svg"]).save_file() {
            self.aviso = match trabajo::guardar(&p, &r.svg) { Ok(()) => format!("Guardado en «{}».", p.display()), Err(e) => e };
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.recibir(&ctx);
        if let Some(p) = self.inicial.take() { self.abrir_ruta(&ctx, p); }
        // arrastrar y soltar un archivo sobre la ventana
        if let Some(p) = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty())) { self.abrir_ruta(&ctx, p); }
        let libre = self.ocupado.is_none();
        egui::Panel::top("barra").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(libre, egui::Button::new("Abrir…")).clicked() {
                    if let Some(p) = rfd::FileDialog::new().add_filter("Imágenes", &["png", "jpg", "jpeg"]).pick_file() { self.abrir_ruta(&ctx, p); }
                }
                ui.separator();
                let hay = self.doc.is_some() && libre;
                if ui.add_enabled(hay, egui::Button::new("Recrear")).clicked() { self.recrear(&ctx, false); }
                if ui.add_enabled(hay, egui::Button::new("Precisión máxima")).on_hover_text("Afina los contornos y corrige hasta que no quede ningún píxel distinto del Original.").clicked() { self.recrear(&ctx, true); }
                ui.add_enabled(libre, egui::Checkbox::new(&mut self.planas, "Tintas planas"));
                ui.separator();
                let hay_rec = self.rec.is_some();
                for (v, t) in [(Vista::Original, "Original"), (Vista::Recreacion, "Recreación"), (Vista::Diferencias, "Diferencias")] {
                    let en = v == Vista::Original || hay_rec;
                    let b = ui.add_enabled(en, egui::Button::new(t).selected(self.vista == v));
                    let b = if v == Vista::Diferencias { b.on_hover_text("Rojo: falta en la recreación. Azul: sobra.") } else { b };
                    if b.clicked() { self.vista = v; }
                }
                ui.separator();
                if ui.add_enabled(hay_rec && libre, egui::Button::new("Guardar SVG…")).clicked() { self.guardar_svg(); }
                let hay_escena = self.rec.as_ref().is_some_and(|r| r.escena.is_some());
                if ui.add_enabled(hay_escena && libre, egui::Button::new("Guardar todo (.zip)…")).clicked() { self.guardar_zip(); }
            });
        });
        egui::Panel::bottom("estado").show(ui, |ui| {
            ui.horizontal(|ui| {
                if let Some((t, t0)) = &self.ocupado { ui.spinner(); ui.label(format!("{t} {:.0} s", t0.elapsed().as_secs_f32())); ctx.request_repaint_after(std::time::Duration::from_millis(250)); }
                else { ui.label(&self.aviso); }
            });
        });
        egui::CentralPanel::default().show(ui, |ui| {
            let i = match self.vista { Vista::Original => 0, Vista::Recreacion => 1, Vista::Diferencias => 2 };
            let Some(t) = self.texturas[i].clone().or_else(|| self.texturas[0].clone()) else {
                ui.centered_and_justified(|ui| ui.label("Arrastra aquí una imagen o pulsa «Abrir…»."));
                return;
            };
            let tam = t.size_vec2(); let disp = ui.available_size();
            if self.zoom == 0.0 { self.zoom = (disp.x / tam.x).min(disp.y / tam.y).min(1.0).max(0.01); }
            // rueda con Ctrl: zoom
            let dz = ui.input(|i| if i.modifiers.command { i.smooth_scroll_delta.y } else { 0.0 });
            if dz != 0.0 { self.zoom = (self.zoom * (1.0 + dz / 400.0)).clamp(0.01, 64.0); }
            egui::ScrollArea::both().show(ui, |ui| { ui.add(egui::Image::new(&t).fit_to_exact_size(tam * self.zoom)); });
        });
    }
}

