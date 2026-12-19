//! La ventana de Recrear: una sola pantalla, minimalista.
//!
//! 1. Sin imagen: una zona grande «Suelta aquí tu imagen» (también se puede pulsar para elegirla).
//! 2. Con imagen: la imagen y un botón grande «Recrear».
//! 3. Con la recreación: Original y Recreación en la misma vista con una barra para comparar, el resultado en una línea
//!    y un solo botón, «Exportar». Lo demás (abrir otra, afinar contornos, motores, diferencias, tema) va en el menú «•••».
//! 4. «Editar texto» (junto a «Exportar»): la app lee el texto y enseña cada caja en un panel a la derecha; al cambiar una
//!    (Intro) la recreación se vuelve a pintar con el texto nuevo en su fuente y lo de detrás reconstruido. «Exportar» da
//!    entonces también el SVG con el texto editable.
use crate::trabajo::{self, Modo, Motor};
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use std::sync::mpsc;

enum Msg {
    Abierto(Result<trabajo::Documento, String>),
    Recreado(Result<trabajo::Recreacion, String>),
    /// el texto leído: los recursos (se cargan una vez), la sesión y la capa editable pintada
    Leido(Result<(std::sync::Arc<trabajo::Recursos>, trabajo::Sesion, Vec<u8>), String>),
    /// un cambio de texto hecho (o por qué no), con la sesión de vuelta y lo pintado
    Cambiado(trabajo::Sesion, Result<&'static str, String>, Vec<u8>),
    /// un trabajo en segundo plano que se rompió por dentro (pánico): el mensaje para el usuario. Sin esto el hilo moría
    /// sin avisar y la ventana se quedaba «ocupada» para siempre.
    Fallo(String),
    /// lotes: los datos leídos, y el lote generado (archivos escritos y carpeta)
    Datos(Result<trabajo::TablaLotes, String>),
    Lote(Result<(trabajo::ResultadoLote, std::path::PathBuf), String>),
    /// «Comprobar este equipo» terminado
    Comprobado(crate::comprobar::Informe),
}

/// Qué exportar con «Exportar».
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Formato { Svg, Png, Zip, SvgTexto }

pub struct App {
    doc: Option<std::sync::Arc<trabajo::Documento>>,
    pub inicial: Option<std::path::PathBuf>,
    rec: Option<trabajo::Recreacion>,
    ocupado: Option<(String, std::time::Instant)>,
    rx: Option<mpsc::Receiver<Msg>>,
    /// mensaje de error o aviso (abajo, en pequeño)
    aviso: String,
    tex_orig: Option<egui::TextureHandle>,
    tex_rec: Option<egui::TextureHandle>,
    tex_dif: Option<egui::TextureHandle>,
    distintos: usize,
    /// dónde está la barra de comparar: 0 = todo Recreación, 1 = todo Original
    corte: f32,
    ver_dif: bool,
    pub motor: Motor,
    pub modo: Modo,
    /// zoom relativo al encaje (1 = la imagen cabe entera) y desplazamiento en px de pantalla
    zoom: f32,
    pan: Vec2,
    preparado: bool,
    /// el último archivo guardado (para la prueba y para el aviso)
    pub guardado: Option<std::path::PathBuf>,
    /// dónde se pintó la imagen la última vez (para la prueba)
    rect_img: Rect,
    /// el texto editable: recursos cargados, la sesión, sus cajas, lo que se escribe en cada una y lo pintado con los cambios
    recursos: Option<std::sync::Arc<trabajo::Recursos>>,
    /// para volver a subir la imagen pintada al exportar (fuera de un fotograma)
    ctx: Option<egui::Context>,
    texto: Option<trabajo::Sesion>,
    lineas: Vec<trabajo::LineaTexto>,
    escrito: Vec<String>,
    pintado_texto: Option<Vec<u8>>,
    cambios: usize,
    /// el Estudio (fase 7): la escena editable (se guarda al salir con «Listo», para volver a entrar) y su vista
    estudio: Option<recrear_estudio::Estudio>,
    vista_estudio: crate::estudio::Vista,
    en_estudio: bool,
    /// lotes (fase 8): los datos, el nombre de cada archivo, los formatos y el progreso (filas hechas, total)
    lote: Option<std::sync::Arc<trabajo::TablaLotes>>,
    lote_patron: String,
    lote_png: bool,
    lote_svg: bool,
    progreso: Option<(std::sync::Arc<std::sync::atomic::AtomicUsize>, usize)>,
    /// el informe de «Comprobar este equipo» (se enseña en su ventana hasta cerrarla)
    informe: Option<crate::comprobar::Informe>,
}

impl Default for App {
    fn default() -> Self {
        App { doc: None, inicial: None, rec: None, ocupado: None, rx: None, aviso: String::new(), tex_orig: None, tex_rec: None, tex_dif: None,
            distintos: 0, corte: 0.5, ver_dif: false, motor: Motor::Fiel, modo: Modo::Exacta, zoom: 1.0, pan: Vec2::ZERO, preparado: false, guardado: None, rect_img: Rect::NOTHING,
            recursos: None, ctx: None, texto: None, lineas: vec![], escrito: vec![], pintado_texto: None, cambios: 0,
            estudio: None, vista_estudio: Default::default(), en_estudio: false,
            lote: None, lote_patron: String::new(), lote_png: true, lote_svg: true, progreso: None, informe: None }
    }
}

const ACENTO: Color32 = Color32::from_rgb(0x25, 0x63, 0xEB);
const ACENTO_OSCURO: Color32 = Color32::from_rgb(0x4F, 0x86, 0xF7);
const BIEN: Color32 = Color32::from_rgb(0x16, 0xA3, 0x4A);

fn textura(ctx: &egui::Context, nombre: &str, w: usize, h: usize, rgba: &[u8]) -> egui::TextureHandle {
    ctx.load_texture(nombre, egui::ColorImage::from_rgba_unmultiplied([w, h], rgba), egui::TextureOptions::NEAREST)
}

/// 1234567 → «1.234.567»
pub fn miles(n: usize) -> String {
    let s = n.to_string(); let b = s.as_bytes(); let mut o = String::new();
    for (i, c) in b.iter().enumerate() { if i > 0 && (b.len() - i) % 3 == 0 { o.push('.'); } o.push(*c as char); }
    o
}
/// 97.25 → «97,25»; nunca redondea a 100 algo que no lo es
pub fn pct(p: f64) -> String { let t = (p * 100.0).floor() / 100.0; format!("{t:.2}").replace('.', ",") }
fn segundos(ms: u128) -> String { if ms < 1000 { format!("{ms} ms") } else { format!("{:.1} s", ms as f64 / 1000.0).replace('.', ",") } }

/// Inter (licencia OFL, en fuentes/) para toda la ventana.
fn fuentes(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    f.font_data.insert("Inter".into(), std::sync::Arc::new(egui::FontData::from_static(include_bytes!("../fuentes/Inter-Regular.otf"))));
    f.font_data.insert("InterSB".into(), std::sync::Arc::new(egui::FontData::from_static(include_bytes!("../fuentes/Inter-SemiBold.otf"))));
    f.families.get_mut(&egui::FontFamily::Proportional).unwrap().insert(0, "Inter".into());
    let mut fuerte = vec!["InterSB".to_string()]; fuerte.extend(f.families[&egui::FontFamily::Proportional].iter().skip(1).cloned());
    f.families.insert(egui::FontFamily::Name("fuerte".into()), fuerte);
    ctx.set_fonts(f);
}

fn estilo(ctx: &egui::Context) {
    for (tema, mut v) in [(egui::Theme::Light, egui::Visuals::light()), (egui::Theme::Dark, egui::Visuals::dark())] {
        let claro = tema == egui::Theme::Light;
        let acento = if claro { ACENTO } else { ACENTO_OSCURO };
        v.panel_fill = if claro { Color32::from_rgb(0xF5, 0xF5, 0xF7) } else { Color32::from_rgb(0x17, 0x17, 0x1A) };
        v.window_fill = if claro { Color32::WHITE } else { Color32::from_rgb(0x22, 0x22, 0x26) };
        v.selection.bg_fill = acento;
        v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        v.hyperlink_color = acento;
        v.widgets.inactive.corner_radius = CornerRadius::same(8); v.widgets.hovered.corner_radius = CornerRadius::same(8);
        v.widgets.active.corner_radius = CornerRadius::same(8); v.widgets.noninteractive.corner_radius = CornerRadius::same(8);
        v.window_corner_radius = CornerRadius::same(12); v.menu_corner_radius = CornerRadius::same(10);
        ctx.set_visuals_of(tema, v);
    }
    ctx.all_styles_mut(|s| {
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
        s.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(14.5));
        s.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(14.5));
        s.text_styles.insert(egui::TextStyle::Small, egui::FontId::proportional(12.5));
    });
}

fn fuerte(t: &str, tam: f32) -> RichText { RichText::new(t).family(egui::FontFamily::Name("fuerte".into())).size(tam) }

impl App {
    fn en_segundo_plano(&mut self, ctx: &egui::Context, que: &str, f: impl FnOnce() -> Msg + Send + 'static) {
        let (tx, rx) = mpsc::channel(); let c = ctx.clone();
        let paso = que.trim_end_matches('…').to_lowercase();
        std::thread::spawn(move || {
            let m = recrear_nucleo::entrada::atrapar(f).unwrap_or_else(|e| Msg::Fallo(format!(
                "Falló un paso interno ({paso}): {}. La app sigue abierta; si se repite, dime este mensaje.", recrear_nucleo::entrada::texto_panico(&*e))));
            let _ = tx.send(m); c.request_repaint();
        });
        self.rx = Some(rx); self.ocupado = Some((que.into(), std::time::Instant::now()));
    }

    /// Vuelve a enseñar la recreación sin la capa de texto (cuando la sesión de texto se pierde por un fallo interno).
    fn volver_a_recreacion(&mut self, ctx: &egui::Context) {
        self.texto = None; self.lineas.clear(); self.escrito.clear(); self.cambios = 0;
        if let Some(px) = self.rec.as_ref().map(|r| r.pintado.clone()) { self.poner_pintado(ctx, px); }
        self.pintado_texto = None;
    }

    pub fn abrir_ruta(&mut self, ctx: &egui::Context, ruta: std::path::PathBuf) {
        if self.ocupado.is_some() { return; }
        self.en_segundo_plano(ctx, "Abriendo…", move || Msg::Abierto(trabajo::abrir(&ruta)));
    }

    /// Otra página del PDF abierto (desde 0).
    pub fn abrir_pagina(&mut self, ctx: &egui::Context, pagina: usize) {
        if self.ocupado.is_some() { return; }
        let Some(d) = self.doc.as_ref() else { return };
        if pagina >= d.paginas || pagina == d.pagina { return; }
        let ruta = d.ruta.clone();
        self.en_segundo_plano(ctx, "Abriendo la página…", move || Msg::Abierto(trabajo::abrir_pagina(&ruta, pagina)));
    }

    fn elegir(&mut self, ctx: &egui::Context) {
        if self.ocupado.is_some() { return; }
        if let Some(p) = rfd::FileDialog::new().add_filter("Imágenes", trabajo::EXTENSIONES).add_filter("Todos los archivos", &["*"]).pick_file() { self.abrir_ruta(ctx, p); }
    }

    pub fn recrear(&mut self, ctx: &egui::Context) {
        let Some(d) = self.doc.clone() else { return };
        if self.ocupado.is_some() { return; }
        let (m, o) = (self.motor, self.modo);
        self.en_segundo_plano(ctx, if o == Modo::Afinada { "Afinando contornos…" } else { "Recreando…" }, move || Msg::Recreado(trabajo::recrear(&d, m, o)));
    }

    fn recibir(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.rx else { return };
        let Ok(m) = rx.try_recv() else { return };
        self.rx = None; self.ocupado = None;
        match m {
            Msg::Abierto(Ok(d)) => {
                self.tex_orig = Some(textura(ctx, "original", d.im.w, d.im.h, &d.im.rgba));
                self.tex_rec = None; self.tex_dif = None; self.aviso.clear();
                self.texto = None; self.lineas.clear(); self.escrito.clear(); self.pintado_texto = None; self.cambios = 0;
                self.estudio = None; self.en_estudio = false;
                self.doc = Some(std::sync::Arc::new(d)); self.rec = None; self.zoom = 1.0; self.pan = Vec2::ZERO; self.corte = 0.5; self.guardado = None;
            }
            Msg::Abierto(Err(e)) | Msg::Recreado(Err(e)) => self.aviso = e,
            Msg::Recreado(Ok(r)) => {
                let d = self.doc.as_ref().unwrap();
                let (dif, n) = trabajo::diferencias(&d.im.rgba, &r.pintado);
                self.tex_rec = Some(textura(ctx, "recreacion", d.im.w, d.im.h, &r.pintado));
                self.tex_dif = Some(textura(ctx, "diferencias", d.im.w, d.im.h, &dif));
                self.distintos = n; self.aviso = r.aviso.clone().unwrap_or_default(); self.corte = 0.5;
                self.texto = None; self.lineas.clear(); self.escrito.clear(); self.pintado_texto = None; self.cambios = 0;
                self.estudio = None; self.en_estudio = false;
                self.rec = Some(r);
            }
            Msg::Leido(Err(e)) => self.aviso = e,
            Msg::Leido(Ok((rs, ses, px))) => {
                self.lineas = ses.lineas(&rs); self.escrito = self.lineas.iter().map(|l| l.texto.clone()).collect();
                self.aviso = if self.lineas.is_empty() { "No encontré texto en esta imagen.".into() } else { format!("{} cajas de texto. Cambia la que quieras y pulsa Intro.", self.lineas.len()) };
                self.recursos = Some(rs); self.texto = Some(ses); self.poner_pintado(ctx, px);
            }
            Msg::Cambiado(ses, res, px) => {
                if let Some(rs) = &self.recursos { self.lineas = ses.lineas(rs); self.escrito = self.lineas.iter().map(|l| l.texto.clone()).collect(); }
                match res { Ok(como) => { self.cambios += 1; self.aviso = format!("Texto cambiado ({como})."); } Err(e) => self.aviso = e }
                self.texto = Some(ses); self.poner_pintado(ctx, px);
            }
            Msg::Datos(Ok(t)) => self.recibir_datos(t),
            Msg::Datos(Err(e)) => self.aviso = e,
            Msg::Lote(r) => { self.progreso = None; self.aviso = match r {
                Ok((res, c)) if res.filas_mal.is_empty() => format!("Lote hecho: {} archivos en «{}».", res.escritos, c.display()),
                Ok((res, c)) => format!("Lote hecho: {} archivos en «{}»; {} filas no cupieron (ver informe-lote.txt).", res.escritos, c.display(), res.filas_mal.len()),
                Err(e) => e }; }
            Msg::Comprobado(inf) => {
                self.progreso = None;
                self.aviso = if inf.ok() { "Comprobación: todo correcto en este equipo.".into() } else { format!("Comprobación: {} fallos (ver la ventana del informe).", inf.fallos()) };
                self.informe = Some(inf);
            }
            Msg::Fallo(e) => {
                self.progreso = None;
                trabajo::anotar_fallo(&e);
                // si falló un cambio de texto, la sesión se fue con el hilo: se vuelve a la recreación (se puede leer otra vez)
                if self.texto.is_none() && !self.lineas.is_empty() { self.volver_a_recreacion(ctx); }
                self.aviso = e;
            }
        }
    }

    /// La capa editable pintada pasa a ser lo que se ve como «Recreación» (y sus diferencias con el Original).
    fn poner_pintado(&mut self, ctx: &egui::Context, px: Vec<u8>) {
        let Some(d) = self.doc.as_ref() else { return };
        if px.len() != d.im.w * d.im.h * 4 { return; }
        let (dif, n) = trabajo::diferencias(&d.im.rgba, &px);
        self.tex_rec = Some(textura(ctx, "recreacion", d.im.w, d.im.h, &px));
        self.tex_dif = Some(textura(ctx, "diferencias", d.im.w, d.im.h, &dif));
        self.distintos = n; self.pintado_texto = Some(px);
    }

    /// «Editar texto»: carga las fuentes y el lector (la primera vez), lee el texto y monta la capa editable.
    pub fn editar_texto(&mut self, ctx: &egui::Context) {
        let (Some(d), Some(r)) = (self.doc.clone(), self.rec.as_ref()) else { return };
        if self.ocupado.is_some() || self.texto.is_some() { return; }
        let rs0 = self.recursos.clone();
        let (escena, exacta) = (match &r.escena { Some(trabajo::Escena::Fiel(e)) => Some(e.clone()), _ => None }, r.exacta.clone());
        self.en_segundo_plano(ctx, "Leyendo el texto…", move || Msg::Leido((|| {
            let rs = match rs0 { Some(rs) => rs, None => std::sync::Arc::new(trabajo::recursos_texto()?) };
            let e = escena.ok_or("La edición de texto necesita la recreación del motor fiel (no la del motor anterior).")?;
            let ses = trabajo::Sesion::abrir(&e, exacta.as_deref(), &d.im.rgba, d.im.w, d.im.h, &rs)?;
            let (_, _, px) = ses.pintar(&rs);
            Ok((rs, ses, px))
        })()));
    }

    /// Cambia el texto de la caja `i` (lo que hace Intro en su campo).
    pub fn cambiar_texto(&mut self, ctx: &egui::Context, i: usize, nuevo: String) {
        if self.ocupado.is_some() { return; }
        let (Some(mut ses), Some(rs), Some(l)) = (self.texto.take(), self.recursos.clone(), self.lineas.get(i).cloned()) else { return };
        self.en_segundo_plano(ctx, "Cambiando el texto…", move || {
            let res = ses.cambiar(&l.uid, &nuevo, &rs);
            let (_, _, px) = ses.pintar(&rs);
            Msg::Cambiado(ses, res, px)
        });
    }

    /// «Estudio»: abre la escena editable (la de antes si ya se entró). Con el texto leído («Editar texto»), sus líneas se editan
    /// dentro con doble clic; si no, las piezas y textos nuevos (con las fuentes libres que trae la app, si están).
    pub fn abrir_estudio(&mut self) {
        if self.ocupado.is_some() { return; }
        if self.estudio.is_none() {
            let (Some(d), Some(r)) = (self.doc.clone(), self.rec.as_ref()) else { return };
            let orig = std::sync::Arc::new(d.im.rgba.clone());
            let est = if let (Some(ses), Some(rs)) = (self.texto.take(), self.recursos.clone()) {
                self.lineas.clear(); self.escrito.clear();
                recrear_estudio::Estudio::nuevo(ses.sc, orig, Some(rs as std::sync::Arc<dyn recrear_estudio::escena::Fuentes>))
            } else {
                let Some(trabajo::Escena::Fiel(e)) = &r.escena else { self.aviso = "El Estudio necesita la recreación del motor fiel.".into(); return };
                let mut sc = recrear_texto::editable::EscenaDoc::de(e);
                if let Some(pe) = &r.exacta { sc.poner_exacta(pe); }
                let (f, _) = trabajo::carpetas_texto();
                let cat = if f.is_dir() { let c = recrear_texto::fuentes::Catalogo::cargar(&f); if c.familias.is_empty() { None } else { Some(std::sync::Arc::new(c) as std::sync::Arc<dyn recrear_estudio::escena::Fuentes>) } } else { None };
                recrear_estudio::Estudio::nuevo(sc, orig, cat)
            };
            self.estudio = Some(est);
            self.vista_estudio = Default::default();
        }
        self.en_estudio = true;
    }
    pub fn estudio(&self) -> Option<&recrear_estudio::Estudio> { self.estudio.as_ref() }
    pub fn estudio_mut(&mut self) -> Option<&mut recrear_estudio::Estudio> { self.estudio.as_mut() }
    pub fn vista_estudio(&self) -> &crate::estudio::Vista { &self.vista_estudio }
    pub fn vista_estudio_mut(&mut self) -> &mut crate::estudio::Vista { &mut self.vista_estudio }
    pub fn en_estudio(&self) -> bool { self.en_estudio }
    /// ¿Hay cambios del Estudio guardados con «Listo»? Entonces lo que se exporta sale de su escena.
    fn con_estudio(&self) -> bool { !self.en_estudio && self.estudio.as_ref().map_or(false, |e| e.hay_cambios()) }

    /// Lotes: elegir los datos, ver qué variable va con qué columna, el nombre de cada archivo y generar.
    fn panel_lotes(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, libre: bool) {
        let flojo = ui.visuals().weak_text_color();
        let vars = trabajo::variables(&self.lineas);
        ui.label(RichText::new("Escribe {{columna}} en las cajas que cambian en cada documento (por ejemplo {{nombre}}) y elige los datos.").color(flojo).size(12.0));
        if vars.is_empty() { ui.label(RichText::new("Todavía ninguna caja tiene variables.").color(flojo).size(12.0)); }
        if ui.add_enabled(libre, egui::Button::new("Datos (CSV, JSON o Excel)…")).clicked() {
            if let Some(p) = rfd::FileDialog::new().add_filter("Datos", &["csv", "tsv", "txt", "json", "xlsx"]).pick_file() {
                self.en_segundo_plano(ctx, "Leyendo los datos…", move || Msg::Datos(trabajo::leer_datos(&p)));
            }
        }
        let Some(t) = self.lote.clone() else { return };
        ui.label(RichText::new(format!("{}: {} filas", t.archivo, t.filas.len())).size(12.5));
        let mut faltan = 0;
        for v in &vars {
            match trabajo::columna_de(v, &t.cols) {
                Some(i) => { ui.label(RichText::new(format!("✓ {{{{{v}}}}} ← «{}»", t.cols[i])).size(12.0)); }
                None => { faltan += 1; ui.label(RichText::new(format!("✗ {{{{{v}}}}}: no hay columna con ese nombre (quedará vacía)")).color(ui.visuals().error_fg_color).size(12.0)); }
            }
        }
        ui.horizontal(|ui| { ui.label(RichText::new("Nombre de cada archivo").size(12.0)); ui.add(egui::TextEdit::singleline(&mut self.lote_patron).desired_width(160.0)); });
        ui.label(RichText::new("{{columna}} pone el dato de la fila; {{n}}, su número.").color(flojo).size(11.5));
        ui.horizontal(|ui| { ui.checkbox(&mut self.lote_png, "Imagen (.png)"); ui.checkbox(&mut self.lote_svg, "SVG con texto editable"); });
        let puede = libre && !vars.is_empty() && (self.lote_png || self.lote_svg) && faltan < vars.len();
        if ui.add_enabled(puede, egui::Button::new(format!("Generar {} documentos…", t.filas.len()))).clicked() {
            if let Some(carpeta) = rfd::FileDialog::new().pick_folder() { self.generar_lote(ctx, carpeta); }
        }
    }

    /// Genera el lote en `carpeta` en segundo plano (lo mismo que el botón «Generar», también para la prueba).
    pub fn generar_lote(&mut self, ctx: &egui::Context, carpeta: std::path::PathBuf) {
        let (Some(ses), Some(rs), Some(t)) = (self.texto.clone(), self.recursos.clone(), self.lote.clone()) else { return };
        if self.ocupado.is_some() { return; }
        let o = trabajo::OpcionesLote { patron: if self.lote_patron.trim().is_empty() { "documento-{{n}}".into() } else { self.lote_patron.clone() }, png: self.lote_png, svg: self.lote_svg };
        let hechos = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        self.progreso = Some((hechos.clone(), t.filas.len()));
        self.en_segundo_plano(ctx, "Generando el lote…", move || Msg::Lote(trabajo::generar_lote(&ses, &rs, &t, &carpeta, &o, &hechos).map(|n| (n, carpeta))));
    }

    /// «Comprobar este equipo»: las pruebas reales en segundo plano, con su progreso (también para la prueba).
    pub fn comprobar_equipo(&mut self, ctx: &egui::Context) {
        if self.ocupado.is_some() { return; }
        let hechos = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        self.progreso = Some((hechos.clone(), crate::comprobar::pasos()));
        self.en_segundo_plano(ctx, "Comprobando este equipo…", move || Msg::Comprobado(crate::comprobar::comprobar(&hechos)));
    }
    pub fn informe_equipo(&self) -> Option<&crate::comprobar::Informe> { self.informe.as_ref() }

    /// La ventana del informe de la comprobación: una línea por prueba, copiar y cerrar.
    fn ventana_informe(&mut self, ctx: &egui::Context) {
        let Some(inf) = self.informe.clone() else { return };
        let mut abierta = true; let mut cerrar = false;
        egui::Window::new("Comprobación de este equipo").open(&mut abierta).collapsible(false).resizable(true).default_width(620.0)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0)).show(ctx, |ui| {
            let (bien, aviso, mal) = (BIEN, Color32::from_rgb(0xD9, 0x7A, 0x06), ui.visuals().error_fg_color);
            ui.label(fuerte(if inf.ok() { "✓ Todo correcto: Recrear funciona bien en este equipo" } else { "✗ Hay fallos: copia el informe y mándalo" }, 15.0).color(if inf.ok() { bien } else { mal }));
            ui.add_space(6.0);
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                for l in &inf.lineas {
                    let (marca, color) = match l.estado { crate::comprobar::Estado::Bien => ("✓", bien), crate::comprobar::Estado::Aviso => ("!", aviso), crate::comprobar::Estado::Mal => ("✗", mal) };
                    ui.horizontal_wrapped(|ui| { ui.label(RichText::new(format!("{marca} {}", l.que)).color(color).strong()); ui.label(RichText::new(&l.detalle).size(12.5)); });
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Copiar informe").clicked() { ui.ctx().copy_text(inf.texto()); }
                if ui.button("Cerrar").clicked() { cerrar = true; }
                ui.label(RichText::new(format!("{:.0} s", inf.segundos)).color(ui.visuals().weak_text_color()).size(12.0));
            });
        });
        if !abierta || cerrar { self.informe = None; }
    }

    /// Para la prueba: carga una tabla de lotes ya leída.
    pub fn poner_lote(&mut self, t: trabajo::TablaLotes) { self.recibir_datos(t); }

    /// Datos de lotes leídos: el aviso, el nombre de cada archivo por defecto (la primera variable) y la tabla.
    fn recibir_datos(&mut self, t: trabajo::TablaLotes) {
        self.aviso = format!("«{}»: {} filas, columnas: {}.", t.archivo, t.filas.len(), t.cols.join(", "));
        if self.lote_patron.is_empty() { self.lote_patron = trabajo::variables(&self.lineas).first().map(|v| format!("{{{{{v}}}}}")).unwrap_or_else(|| "documento-{{n}}".into()); }
        self.lote = Some(std::sync::Arc::new(t));
    }

    pub fn lineas_texto(&self) -> &[trabajo::LineaTexto] { &self.lineas }
    pub fn cambios_texto(&self) -> usize { self.cambios }
    pub fn sesion_texto(&self) -> Option<(&trabajo::Sesion, &trabajo::Recursos)> { Some((self.texto.as_ref()?, self.recursos.as_deref()?)) }
    pub fn pintado_actual(&self) -> Option<&[u8]> { self.pintado_texto.as_deref().or(self.rec.as_ref().map(|r| r.pintado.as_slice())) }

    // ---- para la prueba real (lo mismo que hacen los botones y la barra)
    pub fn aviso(&self) -> &str { &self.aviso }
    pub fn ocupado(&self) -> bool { self.ocupado.is_some() }
    pub fn documento(&self) -> Option<&trabajo::Documento> { self.doc.as_deref() }
    pub fn recreacion(&self) -> Option<&trabajo::Recreacion> { self.rec.as_ref() }
    pub fn distintos(&self) -> usize { self.distintos }
    pub fn corte(&self) -> f32 { self.corte }
    pub fn rect_imagen(&self) -> Rect { self.rect_img }
    pub fn ver_diferencias(&self) -> bool { self.ver_dif }

    /// Lo que hace «Exportar» tras elegir el archivo en el diálogo.
    pub fn exportar_en(&mut self, f: Formato, p: &std::path::Path) -> Result<(), String> {
        let (Some(d), Some(r)) = (&self.doc, &self.rec) else { return Err("Aún no hay recreación.".into()) };
        let estudio = if self.con_estudio() { self.estudio.as_ref().map(recrear_estudio::svg::svg) } else { None };
        let datos = match f {
            Formato::Svg | Formato::SvgTexto if estudio.is_some() => estudio.unwrap().into_bytes(),
            Formato::Svg => r.svg.clone(),
            Formato::SvgTexto => {
                let (Some(t), Some(rs)) = (self.texto.as_mut(), self.recursos.clone()) else { return Err("Primero pulsa «Editar texto».".into()) };
                // todo el texto pasa a editable (no solo lo cambiado); la vista pasa a enseñar eso mismo
                if t.todo_a_texto() > 0 || self.pintado_texto.is_none() {
                    let (_, _, px) = t.pintar(&rs); let s = t.svg(&rs).into_bytes();
                    let ctx = self.ctx.clone(); if let Some(c) = ctx { self.poner_pintado(&c, px); } else { self.pintado_texto = Some(px); }
                    s
                } else { t.svg(&rs).into_bytes() }
            }
            Formato::Png => match &self.pintado_texto { Some(px) => trabajo::png_rgba(d.im.w, d.im.h, px)?, None => trabajo::png(d, r)? },
            Formato::Zip => trabajo::zip(d, r).ok_or("Esta recreación no tiene escena editable.")?.1,
        };
        let res = trabajo::guardar(p, &datos);
        match &res { Ok(()) => { self.guardado = Some(p.to_path_buf()); self.aviso = format!("Guardado en «{}».", p.display()); } Err(e) => self.aviso = e.clone() }
        res
    }

    fn exportar(&mut self, f: Formato) {
        let Some(d) = &self.doc else { return };
        let base = std::path::Path::new(&d.nombre).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or("recreacion".into());
        let (nombre, filtro, ext) = match f {
            Formato::Svg => (format!("{base}-recreacion.svg"), "SVG", "svg"),
            Formato::Png => (format!("{base}-recreacion.png"), "PNG", "png"),
            Formato::Zip => (recrear_nucleo::exportar::nombre_zip(&d.nombre), "ZIP", "zip"),
            Formato::SvgTexto => (format!("{base}-texto-editable.svg"), "SVG", "svg"),
        };
        if let Some(p) = rfd::FileDialog::new().set_file_name(nombre).add_filter(filtro, &[ext]).save_file() {
            // exportar corre en este hilo: un fallo interno se avisa en vez de cerrar la ventana (y perder lo hecho)
            if let Err(e) = recrear_nucleo::entrada::atrapar(|| self.exportar_en(f, &p)) {
                self.aviso = format!("No pude exportar por un fallo interno ({}). Lo demás sigue como estaba.", recrear_nucleo::entrada::texto_panico(&*e));
            }
        }
    }

    /// El menú «•••»: lo que no hace falta a cada rato.
    fn menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let libre = self.ocupado.is_none();
        if ui.add_enabled(libre, egui::Button::new("Abrir otra imagen…").shortcut_text("Ctrl+O")).clicked() { ui.close(); self.elegir(ctx); }
        ui.separator();
        let mut afinar = self.modo == Modo::Afinada;
        if ui.add_enabled(libre, egui::Checkbox::new(&mut afinar, "Afinar contornos (más lento)")).on_hover_text("Ajusta cada forma al borde real antes de corregir: menos píxeles en la capa de corrección.").changed() {
            self.modo = if afinar { Modo::Afinada } else { Modo::Exacta };
        }
        let mut planas = self.motor == Motor::Planas;
        if ui.add_enabled(libre, egui::Checkbox::new(&mut planas, "Tintas planas")).changed() { self.motor = if planas { Motor::Planas } else { Motor::Fiel }; }
        let mut ant = self.motor == Motor::Anterior;
        if ui.add_enabled(libre, egui::Checkbox::new(&mut ant, "Motor anterior")).on_hover_text("Círculos, elipses, rectángulos y arcos medidos, como el motor anterior de la app web.").changed() { self.motor = if ant { Motor::Anterior } else { Motor::Fiel }; }
        let mut sin = self.modo == Modo::Formas;
        if ui.add_enabled(libre, egui::Checkbox::new(&mut sin, "Solo formas, sin corrección")).on_hover_text("Como la app web: sin la capa que deja la recreación idéntica al Original.").changed() { self.modo = if sin { Modo::Formas } else { Modo::Exacta }; }
        ui.separator();
        ui.add_enabled(self.rec.is_some(), egui::Checkbox::new(&mut self.ver_dif, "Ver diferencias")).on_hover_text("Rojo: falta en la recreación. Azul: sobra.");
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Tema");
            let mut t = ctx.options(|o| o.theme_preference);
            let a = t;
            ui.selectable_value(&mut t, egui::ThemePreference::System, "Sistema");
            ui.selectable_value(&mut t, egui::ThemePreference::Light, "Claro");
            ui.selectable_value(&mut t, egui::ThemePreference::Dark, "Oscuro");
            if t != a { ctx.set_theme(t); }
        });
        ui.separator();
        if ui.add_enabled(libre, egui::Button::new("Comprobar este equipo…")).on_hover_text("Prueba de verdad en este PC: recreación 1:1 de varios formatos, la gráfica frente al procesador y el lector de texto.").clicked() { ui.close(); self.comprobar_equipo(ctx); }
        // qué hace las comparaciones de píxeles (el resultado es el mismo en las dos) y la versión
        let g = recrear_nucleo::comparar::instalado().map(|n| format!("Comparaciones en la gráfica: {n}")).unwrap_or_else(|| "Comparaciones en el procesador".into());
        ui.label(RichText::new(g).size(11.5).color(ui.visuals().weak_text_color()));
        ui.label(RichText::new(format!("Recrear {}", env!("CARGO_PKG_VERSION"))).size(11.5).color(ui.visuals().weak_text_color()));
    }

    /// La vista de la imagen. Con recreación: la barra de comparar (izquierda Original, derecha Recreación).
    fn vista(&mut self, ui: &mut egui::Ui, zona: Rect) {
        let Some(t0) = self.tex_orig.clone() else { return };
        let tam = t0.resolution_vec2();
        // cabe entera; una imagen pequeña se amplía por un factor entero (píxeles nítidos) hasta unos 320 px de lado
        let cabe = (zona.width() / tam.x).min(zona.height() / tam.y);
        let encaje = if cabe <= 1.0 { cabe } else { cabe.min((320.0 / tam.x.max(tam.y)).floor().max(1.0)) }.max(0.001);
        let esc = encaje * self.zoom;
        let r = Rect::from_center_size(zona.center() + self.pan, tam * esc);
        let resp = ui.interact(zona, ui.scope_id().with("vista"), Sense::click_and_drag()).on_hover_cursor(if self.rec.is_some() { egui::CursorIcon::ResizeHorizontal } else { egui::CursorIcon::Default });
        // zoom con Ctrl + rueda, centrado en el cursor; desplazar con la rueda; doble clic: volver a encajar
        if resp.hovered() {
            let (dz, ds, cur) = ui.input(|i| (if i.modifiers.command { i.smooth_scroll_delta.y } else { 0.0 }, if i.modifiers.command { Vec2::ZERO } else { i.smooth_scroll_delta }, i.pointer.hover_pos()));
            if dz != 0.0 { let z0 = self.zoom; self.zoom = (self.zoom * (1.0 + dz / 300.0)).clamp(1.0, 64.0 / encaje.max(1e-3)); if let Some(c) = cur { let k = self.zoom / z0; let o = c - zona.center(); self.pan = o - (o - self.pan) * k; } }
            if ds != Vec2::ZERO && self.zoom > 1.0 { self.pan += ds; }
        }
        if resp.double_clicked() { self.zoom = 1.0; self.pan = Vec2::ZERO; }
        let hay = self.rec.is_some();
        resp.widget_info(|| egui::WidgetInfo::labeled(if hay { egui::accesskit::Role::Slider } else { egui::accesskit::Role::Image }, true, if hay { "Comparar" } else { "Imagen" }));
        let pintor = ui.painter_at(zona);
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        // tablero sutil bajo la imagen para ver su borde
        pintor.rect_stroke(r.expand(0.5), 0, Stroke::new(1.0, ui.visuals().weak_text_color().gamma_multiply(0.25)), StrokeKind::Outside);
        let Some(trec) = (if self.ver_dif { self.tex_dif.clone() } else { self.tex_rec.clone() }) else {
            pintor.image(t0.id(), r, uv, Color32::WHITE);
            return;
        };
        if resp.dragged() || resp.clicked() || resp.drag_started() {
            if let Some(p) = resp.interact_pointer_pos() { self.corte = ((p.x - r.left()) / r.width()).clamp(0.0, 1.0); }
        }
        self.rect_img = r;
        let x = r.left() + r.width() * self.corte;
        let izq = Rect::from_min_max(r.min, Pos2::new(x, r.max.y)); let der = Rect::from_min_max(Pos2::new(x, r.min.y), r.max);
        pintor.with_clip_rect(izq.intersect(zona)).image(t0.id(), r, uv, Color32::WHITE);
        pintor.with_clip_rect(der.intersect(zona)).image(trec.id(), r, uv, Color32::WHITE);
        // la barra y su asa
        let yv = (r.top().max(zona.top()), r.bottom().min(zona.bottom()));
        pintor.line_segment([Pos2::new(x, yv.0), Pos2::new(x, yv.1)], Stroke::new(2.0, Color32::WHITE));
        pintor.line_segment([Pos2::new(x - 1.5, yv.0), Pos2::new(x - 1.5, yv.1)], Stroke::new(1.0, Color32::from_black_alpha(60)));
        let c = Pos2::new(x, (yv.0 + yv.1) / 2.0);
        pintor.circle_filled(c, 15.0, Color32::WHITE); pintor.circle_stroke(c, 15.0, Stroke::new(1.0, Color32::from_black_alpha(70)));
        let fl = Color32::from_rgb(0x33, 0x33, 0x38);
        pintor.add(egui::Shape::convex_polygon(vec![c + egui::vec2(-10.0, 0.0), c + egui::vec2(-4.0, -5.0), c + egui::vec2(-4.0, 5.0)], fl, Stroke::NONE));
        pintor.add(egui::Shape::convex_polygon(vec![c + egui::vec2(10.0, 0.0), c + egui::vec2(4.0, 5.0), c + egui::vec2(4.0, -5.0)], fl, Stroke::NONE));
        // etiquetas
        let etiqueta = |texto: &str, a: Pos2, derecha: bool| {
            let g = pintor.layout_no_wrap(texto.to_string(), egui::FontId::proportional(12.5), Color32::WHITE);
            let mut rr = Rect::from_min_size(a, g.size() + egui::vec2(16.0, 8.0));
            if derecha { rr = rr.translate(egui::vec2(-rr.width(), 0.0)); }
            pintor.rect_filled(rr, 10, Color32::from_black_alpha(150));
            pintor.galley(rr.min + egui::vec2(8.0, 4.0), g, Color32::WHITE);
        };
        let top = r.top().max(zona.top()) + 10.0;
        let caben = r.width() >= 200.0;
        if caben && self.corte > 0.08 { etiqueta("Original", Pos2::new(r.left().max(zona.left()) + 10.0, top), false); }
        if caben && self.corte < 0.92 { etiqueta(if self.ver_dif { "Diferencias" } else { "Recreación" }, Pos2::new(r.right().min(zona.right()) - 10.0, top), true); }
    }
}

impl App {
    /// El panel del texto: una fila por caja, con su texto para cambiarlo y la fuente con la que se recrea.
    fn panel_texto(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, libre: bool) {
        let flojo = ui.visuals().weak_text_color();
        let mut cambiar = None;
        egui::Panel::right("texto").resizable(true).default_size(340.0).frame(egui::Frame::new().fill(ui.visuals().window_fill).inner_margin(egui::Margin::symmetric(14, 12))).show(ui, |ui| {
            ui.label(fuerte("Texto", 16.0));
            ui.label(RichText::new("Cambia una caja y pulsa Intro. El texto nuevo sale en su misma fuente.").color(flojo).size(12.5));
            ui.add_space(4.0);
            egui::CollapsingHeader::new("Lotes: un documento por fila de datos").id_salt("lotes").show(ui, |ui| { self.panel_lotes(ui, ctx, libre); });
            ui.add_space(6.0);
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                for (i, l) in self.lineas.iter().enumerate() {
                    let Some(buf) = self.escrito.get_mut(i) else { continue };
                    let multi = l.texto.contains('\n') || l.texto.chars().count() > 60;
                    let campo = if multi { egui::TextEdit::multiline(buf).desired_rows(2) } else { egui::TextEdit::singleline(buf) };
                    let r = ui.add_enabled(libre, campo.desired_width(f32::INFINITY).id_salt(("caja", i)));
                    let intro = r.lost_focus() && ui.input(|k| k.key_pressed(egui::Key::Enter));
                    if intro && *buf != l.texto { cambiar = Some((i, buf.clone())); }
                    let mut f = format!("{} {}", l.fuente, l.grosor); if l.cursiva { f.push_str(" cursiva"); } if l.instalada { f.push_str("  ·  instalada"); }
                    ui.label(RichText::new(f).color(flojo).size(11.5));
                    ui.add_space(4.0);
                }
            });
        });
        if let Some((i, t)) = cambiar { self.cambiar_texto(ctx, i, t); }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if !self.preparado { fuentes(&ctx); estilo(&ctx); self.preparado = true; self.ctx = Some(ctx.clone()); }
        self.recibir(&ctx);
        if let Some(p) = self.inicial.take() { self.abrir_ruta(&ctx, p); }
        // soltar un archivo en cualquier sitio de la ventana
        if let Some(p) = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty())) { self.abrir_ruta(&ctx, p); }
        let encima = ctx.input(|i| !i.raw.hovered_files.is_empty());
        let libre = self.ocupado.is_none();
        // atajos
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::O)) { self.elegir(&ctx); }
        if libre && self.doc.is_some() && self.rec.is_none() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) { self.recrear(&ctx); }
        if libre && self.rec.is_some() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S)) { self.exportar(Formato::Svg); }
        let acento = if ui.visuals().dark_mode { ACENTO_OSCURO } else { ACENTO };
        let flojo = ui.visuals().weak_text_color();

        if self.en_estudio {
            if let Some(mut est) = self.estudio.take() {
                let acc = self.vista_estudio.ui(ui, &mut est);
                match acc {
                    crate::estudio::Accion::Nada => {}
                    crate::estudio::Accion::Listo => {
                        est.terminar_texto(); est.repintar(); self.en_estudio = false;
                        let px = est.lienzo.px.clone(); self.poner_pintado(&ctx, px);
                        self.aviso = if est.hay_cambios() { "Cambios del Estudio guardados: «Exportar» ya los lleva.".into() } else { String::new() };
                    }
                    crate::estudio::Accion::Cancelar => { est.cancelar(); est.repintar(); self.en_estudio = false; }
                }
                self.estudio = Some(est);
            }
            return;
        }

        egui::Panel::top("cabecera").frame(egui::Frame::new().fill(ui.visuals().panel_fill).inner_margin(egui::Margin::symmetric(16, 10))).show(ui, |ui| {
            ui.horizontal(|ui| {
                // el nombre de la app, pintado (no es un botón ni se confunde con «Recrear»)
                let g = ui.painter().layout_no_wrap("Recrear".into(), egui::FontId::new(16.0, egui::FontFamily::Name("fuerte".into())), ui.visuals().text_color());
                let (rr, _) = ui.allocate_exact_size(g.size(), Sense::hover()); ui.painter().galley(rr.min, g, Color32::WHITE);
                if let Some(d) = &self.doc { ui.label(RichText::new(format!("  {}  ·  {} × {} px", d.nombre, miles(d.im.w), miles(d.im.h))).color(flojo).size(13.0)); }
                // PDF de varias páginas: cuál se ve y pasar a otra
                let mut ir = None;
                if let Some(d) = self.doc.as_ref().filter(|d| d.paginas > 1) {
                    let libre = self.ocupado.is_none();
                    if ui.add_enabled(libre && d.pagina > 0, egui::Button::new("‹").small()).on_hover_text("Página anterior").clicked() { ir = Some(d.pagina - 1); }
                    ui.label(RichText::new(format!("página {} de {}", d.pagina + 1, d.paginas)).color(flojo).size(13.0));
                    if ui.add_enabled(libre && d.pagina + 1 < d.paginas, egui::Button::new("›").small()).on_hover_text("Página siguiente").clicked() { ir = Some(d.pagina + 1); }
                }
                if let Some(i) = ir { self.abrir_pagina(&ctx, i); }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.menu_button(RichText::new("•••").size(15.0), |ui| { ui.set_min_width(250.0); self.menu(ui, &ctx); }).response.on_hover_text("Más opciones");
                });
            });
        });

        if self.texto.is_some() { self.panel_texto(ui, &ctx, libre); }
        self.ventana_informe(&ctx);

        egui::CentralPanel::default().frame(egui::Frame::new().fill(ui.visuals().panel_fill).inner_margin(egui::Margin { left: 24, right: 24, top: 8, bottom: 20 })).show(ui, |ui| {
            let total = ui.available_rect_before_wrap();
            // 1. sin imagen: la zona para soltar
            if self.doc.is_none() {
                let caja = Rect::from_center_size(total.center(), egui::vec2(total.width().min(560.0), total.height().min(320.0)));
                let resp = ui.interact(caja, ui.scope_id().with("soltar"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                let activo = encima || resp.hovered();
                let p = ui.painter();
                p.rect_filled(caja, 18, if activo { acento.gamma_multiply(0.08) } else { ui.visuals().window_fill });
                p.rect_stroke(caja, 18, Stroke::new(if activo { 2.0 } else { 1.5 }, if activo { acento } else { flojo.gamma_multiply(0.45) }), StrokeKind::Inside);
                let c = caja.center();
                // flecha hacia arriba
                p.circle_filled(c - egui::vec2(0.0, 46.0), 26.0, acento.gamma_multiply(0.12));
                p.line_segment([c - egui::vec2(0.0, 58.0), c - egui::vec2(0.0, 34.0)], Stroke::new(2.5, acento));
                p.line_segment([c - egui::vec2(0.0, 58.0), c - egui::vec2(9.0, 49.0)], Stroke::new(2.5, acento));
                p.line_segment([c - egui::vec2(0.0, 58.0), c - egui::vec2(-9.0, 49.0)], Stroke::new(2.5, acento));
                let tc = ui.visuals().text_color();
                p.text(c + egui::vec2(0.0, 6.0), egui::Align2::CENTER_CENTER, if self.ocupado.is_some() { "Abriendo…" } else { "Suelta aquí tu imagen" }, egui::FontId::new(22.0, egui::FontFamily::Name("fuerte".into())), tc);
                p.text(c + egui::vec2(0.0, 38.0), egui::Align2::CENTER_CENTER, format!("o haz clic para elegirla  ·  {}", trabajo::FORMATOS), egui::FontId::proportional(14.0), flojo);
                if !self.aviso.is_empty() { p.text(c + egui::vec2(0.0, 78.0), egui::Align2::CENTER_CENTER, &self.aviso, egui::FontId::proportional(13.0), ui.visuals().error_fg_color); }
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Button, true, "Elegir imagen"));
                if resp.clicked() { self.elegir(&ctx); }
                return;
            }
            // 2 y 3: la imagen arriba, la barra de abajo con el resultado y el botón
            let alto_pie = 84.0;
            let zona = Rect::from_min_max(total.min, Pos2::new(total.max.x, total.max.y - alto_pie));
            self.vista(ui, zona);
            if encima { ui.painter().rect_stroke(zona, 14, Stroke::new(2.0, acento), StrokeKind::Inside); }
            if let Some((t, t0)) = &self.ocupado {
                let caja = Rect::from_center_size(zona.center(), egui::vec2(240.0, 56.0));
                ui.painter().rect_filled(caja, 14, ui.visuals().window_fill.gamma_multiply(0.96));
                ui.scope_builder(egui::UiBuilder::new().max_rect(caja.shrink2(egui::vec2(18.0, 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)), |ui| {
                    ui.spinner();
                    let pr = self.progreso.as_ref().map(|(h, n)| format!("  {} de {}", h.load(std::sync::atomic::Ordering::Relaxed), n)).unwrap_or_default();
                    ui.label(format!("{t}{pr}  {:.0} s", t0.elapsed().as_secs_f32()));
                });
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            }
            let pie = Rect::from_min_max(Pos2::new(total.min.x, total.max.y - alto_pie + 12.0), total.max);
            ui.scope_builder(egui::UiBuilder::new().max_rect(pie).layout(egui::Layout::top_down(egui::Align::Center)), |ui| {
                match &self.rec {
                    None => {
                        let b = egui::Button::new(fuerte("Recrear", 17.0).color(Color32::WHITE)).fill(acento).min_size(egui::vec2(200.0, 46.0)).corner_radius(23);
                        if ui.add_enabled(libre, b).on_hover_text("Intro").clicked() { self.recrear(&ctx); }
                        if !self.aviso.is_empty() { ui.label(RichText::new(&self.aviso).color(ui.visuals().error_fg_color).size(13.0)); }
                    }
                    Some(r) => {
                        let identica = r.quedan == 0 && r.quedan_svg == 0;
                        let (linea, detalle) = (
                            if identica { "✓ Idéntica al original: 0 píxeles distintos".to_string() } else { format!("{} píxeles distintos del original", miles(self.distintos)) },
                            {
                                let mut s = format!("Formas editables: {} %  ·  {} piezas", pct(r.nota_formas), miles(r.piezas));
                                if r.corregidos > 0 { s.push_str(&format!("  ·  corrección exacta: {} px", miles(r.corregidos))); }
                                s.push_str(&format!("  ·  {}", segundos(r.ms))); s
                            });
                        let mut exportar = None; let mut editar = false; let mut estudio = false;
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(fuerte(&linea, 15.5).color(if identica { BIEN } else { ui.visuals().text_color() }));
                                ui.label(RichText::new(&detalle).color(flojo).size(12.5));
                                if !self.aviso.is_empty() { ui.label(RichText::new(&self.aviso).color(flojo).size(12.0)); }
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let b = ui.add_enabled(libre, egui::Button::new(fuerte("Exportar", 15.0).color(Color32::WHITE)).fill(acento).min_size(egui::vec2(132.0, 40.0)).corner_radius(20));
                                let hay_texto = self.texto.is_some() || self.con_estudio();
                                if ui.add_enabled(libre && matches!(r.escena, Some(trabajo::Escena::Fiel(_))), egui::Button::new(fuerte("Estudio", 15.0)).min_size(egui::vec2(112.0, 40.0)).corner_radius(20))
                                    .on_hover_text("Mover, borrar o cambiar de color las piezas y escribir textos, con deshacer.").clicked() { estudio = true; }
                                if self.texto.is_none() && ui.add_enabled(libre && matches!(r.escena, Some(trabajo::Escena::Fiel(_))), egui::Button::new(fuerte("Editar texto", 15.0)).min_size(egui::vec2(132.0, 40.0)).corner_radius(20))
                                    .on_hover_text("Lee el texto de la imagen para cambiarlo en su misma fuente.").clicked() { editar = true; }
                                egui::Popup::menu(&b).show(|ui| {
                                    ui.set_min_width(230.0);
                                    if hay_texto && ui.button("SVG con texto editable (.svg)").clicked() { exportar = Some(Formato::SvgTexto); }
                                    if ui.button("SVG idéntico (.svg)").clicked() { exportar = Some(Formato::Svg); }
                                    if ui.button("Imagen (.png)").clicked() { exportar = Some(Formato::Png); }
                                    if ui.add_enabled(r.escena.is_some(), egui::Button::new("Paquete editable (.zip)")).clicked() { exportar = Some(Formato::Zip); }
                                });
                            });
                        });
                        if let Some(f) = exportar { self.exportar(f); }
                        if editar { self.editar_texto(&ctx); }
                        if estudio { self.abrir_estudio(); }
                    }
                }
            });
        });
    }
}
