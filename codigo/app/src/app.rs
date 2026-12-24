//! La ventana de Recrear: una sola pantalla, minimalista.
//!
//! 1. Sin imagen: una zona grande «Suelta aquí tu imagen» (también se puede pulsar para elegirla).
//! 2. Con imagen: la imagen y un botón grande «Recrear».
//! 3. Con la recreación: Original y Recreación en la misma vista con una barra para comparar, el resultado en una línea
//!    y un solo botón, «Exportar». Lo demás (abrir otra, afinar contornos, motores, diferencias, tema) va en el menú «•••».
//! 4. «Editar texto» (junto a «Exportar»): la app lee el texto y enseña cada caja en un panel a la derecha; al cambiar una
//!    (Intro) la recreación se vuelve a pintar con el texto nuevo en su fuente y lo de detrás reconstruido. «Exportar» da
//!    entonces también el SVG con el texto editable.
mod rendimiento;
mod unificada;
mod recorrido;
mod proyecto;
pub mod catalogo;
mod piloto;
mod directo;
mod capas_ui;
pub(crate) mod visor;
mod comparacion;
mod progreso;
mod medidas;
mod verificacion;
pub use verificacion::RevisionArchivo;
use visor::textura;
use crate::trabajo::{self, Modo, Motor};
use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, StrokeKind};
use std::sync::mpsc;

enum Msg {
    Dividida(Result<crate::creativo::Division,String>),
    Zonas(Result<(trabajo::Documento,std::sync::Arc<[u32]>),String>),
    Plantilla(Result<String,String>),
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
pub enum Formato { Svg, Png, Zip, SvgTexto, SvgCurvas }

pub struct App {
    edicion:Option<crate::creativo::Taller>,
    unidad:unificada::Unidad,
    proyecto: proyecto::Proyecto,
    piloto:piloto::Piloto,
    pub catalogo:catalogo::Catalogo,
    capas: Option<capas_ui::Editor>,
    directo: Option<directo::Editor>,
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
    // Solo mientras se ven las diferencias y la textura de respaldo está reducida.
    dif_nativa: Option<Vec<u8>>,
    detalle: [visor::Detalle;2],
    distintos: usize,
    visor: comparacion::Comparacion,
    ver_dif: bool,
    pub motor: Motor,
    pub modo: Modo,
    muestreo: u8,
    ancho_bordes: usize,
    rendimiento: rendimiento::Medidor,
    preparado: bool,
    /// el último archivo guardado (para la prueba y para el aviso)
    pub guardado: Option<std::path::PathBuf>,
    revision: Option<Result<RevisionArchivo,String>>,
    mostrar_revision: bool,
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
    /// Antes de abrir el Estudio la escena ya contenía ediciones de la vista de texto.
    estudio_base_editada: bool,
    /// lotes (fase 8): los datos, el nombre de cada archivo, los formatos y el progreso (filas hechas, total)
    lote: Option<std::sync::Arc<trabajo::TablaLotes>>,
    lote_patron: String,
    lote_png: bool,
    lote_svg: bool,
    progreso: Option<(std::sync::Arc<std::sync::atomic::AtomicUsize>, usize)>,
    /// el informe de «Comprobar este equipo» (se enseña en su ventana hasta cerrarla)
    informe: Option<crate::comprobar::Informe>,
    /// «Afinar contornos» en marcha: su control (por dónde va, «Detener», tope) y el tope elegido (minutos; None = sin tope)
    afinado: Option<std::sync::Arc<recrear_nucleo::precision::Control>>,
    tope_afinado: Option<u32>,
    /// el texto del documento que se lee al abrir el Estudio (para elegir y escribir textos enteros, no letra a letra) y el
    /// leído que espera porque ya había cambios en el Estudio
    lectura_estudio: Option<mpsc::Receiver<Result<(std::sync::Arc<trabajo::Recursos>, trabajo::Sesion), String>>>,
    texto_estudio: Option<(std::sync::Arc<trabajo::Recursos>, trabajo::Sesion)>,
    /// «Editar texto» se pulsó mientras el texto ya se leía en segundo plano: sigue en cuanto llega
    editar_al_leer: bool,
}

impl Default for App {
    fn default() -> Self {
        App { edicion:None,unidad:Default::default(),piloto:Default::default(), catalogo:Default::default(), proyecto:Default::default(), capas:None, directo:None, ancho_bordes:0, rendimiento:Default::default(), muestreo: if cfg!(feature="solo-capas") {1} else {crate::formatos::muestreo_predeterminado()}, doc: None, inicial: None, rec: None, ocupado: None, rx: None, aviso: String::new(), tex_orig: None, tex_rec: None, tex_dif: None, detalle:Default::default(),
            dif_nativa: None, distintos: 0, visor: Default::default(), ver_dif: false, motor: Motor::Fiel, modo: Modo::Exacta, preparado: false, guardado: None, revision: None, mostrar_revision: false, rect_img: Rect::NOTHING,
            recursos: None, ctx: None, texto: None, lineas: vec![], escrito: vec![], pintado_texto: None, cambios: 0,
            estudio: None, vista_estudio: Default::default(), en_estudio: false, estudio_base_editada: false,
            lote: None, lote_patron: String::new(), lote_png: true, lote_svg: true, progreso: None, informe: None, afinado: None, tope_afinado: None, lectura_estudio: None, texto_estudio: None, editar_al_leer: false }
    }
}

const ACENTO: Color32 = Color32::from_rgb(83,69,204);
const ACENTO_OSCURO: Color32 = Color32::from_rgb(113,96,225);
const BIEN: Color32 = Color32::from_rgb(0x16, 0xA3, 0x4A);

/// 1234567 → «1.234.567»
pub fn miles(n: usize) -> String {
    let s = n.to_string(); let b = s.as_bytes(); let mut o = String::new();
    for (i, c) in b.iter().enumerate() { if i > 0 && (b.len() - i) % 3 == 0 { o.push('.'); } o.push(*c as char); }
    o
}
/// 97.25 → «97,25»; nunca redondea a 100 algo que no lo es
pub fn pct(p: f64) -> String { let t = (p * 100.0).floor() / 100.0; format!("{t:.2}").replace('.', ",") }
/// Un tiempo largo como reloj: «45 s», «2:05», «1:02:03».
fn reloj(ms: u64) -> String { let s = ms / 1000; if s < 60 { format!("{s} s") } else if s < 3600 { format!("{}:{:02}", s / 60, s % 60) } else { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } }
/// Lo que falta, redondeado como se dice: «menos de 1 min», «unos 7 min», «1 h 20 min».
fn falta(ms: u64) -> String { let m = (ms as f64 / 60000.0).round() as u64; if ms < 60000 { "menos de 1 min".into() } else if m < 60 { format!("unos {m} min") } else { format!("{} h {} min", m / 60, m % 60) } }
const TOPES: [(Option<u32>, &str); 7] = [(None, "Sin tope"), (Some(5), "5 min"), (Some(15), "15 min"), (Some(30), "30 min"), (Some(60), "1 h"), (Some(120), "2 h"), (Some(240), "4 h")];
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
        v.panel_fill = if claro { Color32::WHITE } else {Color32::from_rgb(32,33,37)};
        v.widgets.inactive.weak_bg_fill=if claro {Color32::from_rgb(243,244,248)} else {Color32::from_rgb(45,47,54)};
        v.widgets.hovered.weak_bg_fill=if claro{Color32::from_rgb(232,229,253)}else{Color32::from_rgb(59,57,83)};
        v.widgets.hovered.bg_stroke=Stroke::NONE;
        v.widgets.active.bg_stroke=Stroke::new(1.,acento);
        v.widgets.noninteractive.bg_stroke=Stroke::new(1.,if claro{Color32::from_rgb(227,229,236)}else{Color32::from_rgb(55,56,63)});
        v.window_fill = if claro { Color32::WHITE } else { Color32::from_rgb(0x22, 0x22, 0x26) };
        v.text_edit_bg_color = Some(if claro { Color32::from_rgb(0xEC, 0xF0, 0xF6) } else { Color32::from_rgb(0x10, 0x11, 0x14) });
        v.weak_text_color = Some(if claro { Color32::from_rgb(0x59, 0x61, 0x70) } else { Color32::from_rgb(0xAD, 0xB4, 0xBF) });
        v.selection.bg_fill = acento;
        v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        v.hyperlink_color = acento;
        v.widgets.inactive.corner_radius = CornerRadius::same(8); v.widgets.hovered.corner_radius = CornerRadius::same(8);
        v.widgets.active.corner_radius = CornerRadius::same(8); v.widgets.noninteractive.corner_radius = CornerRadius::same(8);
        v.window_corner_radius = CornerRadius::same(12); v.menu_corner_radius = CornerRadius::same(10);
        ctx.set_visuals_of(tema, v);
    }
    ctx.all_styles_mut(|s| {
        s.spacing.button_padding = egui::vec2(9.0, 6.0);
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
        s.text_styles.insert(egui::TextStyle::Body, egui::FontId::proportional(13.5));
        s.text_styles.insert(egui::TextStyle::Button, egui::FontId::proportional(13.5));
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
        if ruta.extension().is_some_and(|s|s.eq_ignore_ascii_case("recrear")) {
            if let Err(e)=self.abrir_proyecto_en(ctx,&ruta){self.aviso=e;}
            return;
        }
        let nivel = self.muestreo;
        self.en_segundo_plano(ctx, "Abriendo…", move || Msg::Abierto(trabajo::abrir_nivel(&ruta, 0, nivel)));
    }

    pub fn abrir_rgb(&mut self,ctx:&egui::Context,p:std::path::PathBuf) {
        if self.ocupado.is_none() {
            self.en_segundo_plano(ctx,"Leyendo los canales RGB…",move||Msg::Abierto(trabajo::abrir_rgb(&p)));
        }
    }

    /// Otra página del PDF abierto (desde 0).
    pub fn abrir_pagina(&mut self, ctx: &egui::Context, pagina: usize) {
        if self.ocupado.is_some() { return; }
        let Some(d) = self.doc.as_ref() else { return };
        if pagina >= d.paginas || pagina == d.pagina { return; }
        self.unidad.cambio_pagina=true;
        let ruta = d.ruta.clone();
        let nivel = self.muestreo;
        if ruta.as_os_str().is_empty() && let Some(n)=&d.nativa {
            let (nombre,b)=(d.nombre.clone(),n.original().to_vec());
            self.en_segundo_plano(ctx,"Abriendo la página…",move||Msg::Abierto(trabajo::abrir_bytes_nivel(&nombre,&b,pagina,nivel)));
        }else{
            self.en_segundo_plano(ctx, "Abriendo la página…", move || Msg::Abierto(trabajo::abrir_nivel(&ruta, pagina, nivel)));
        }
    }

    fn elegir(&mut self, ctx: &egui::Context) {
        if self.ocupado.is_some() { return; }
        if let Some(p) = rfd::FileDialog::new().add_filter("Documentos y proyectos", &[trabajo::EXTENSIONES, &["recrear"]].concat()).add_filter("Todos los archivos", &["*"]).pick_file() { self.abrir_ruta(ctx, p); }
    }

    pub fn recrear(&mut self, ctx: &egui::Context) {
        let Some(d) = self.doc.clone() else { return };
        if self.ocupado.is_some() { return; }
        let (m, o) = (self.motor, if self.motor.es_particion() {Modo::Formas} else {self.modo});
        let ctl = std::sync::Arc::new(recrear_nucleo::precision::Control::default());
        if let Some(min) = self.tope_afinado { ctl.poner_tope(Some(min as f64 * 60.0)); }
        self.rendimiento=Default::default();
        self.afinado = (o == Modo::Afinada).then(|| ctl.clone());
        self.en_segundo_plano(ctx, if o == Modo::Afinada { "Afinando contornos…" } else { "Recreando…" }, move || Msg::Recreado(trabajo::recrear_con(&d, m, o, &ctl)));
    }

    fn recibir(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.rx else { return };
        let Ok(m) = rx.try_recv() else { return };
        self.rx = None; self.ocupado = None; self.afinado = None;
        let pagina=std::mem::take(&mut self.unidad.cambio_pagina);
        match m {
            Msg::Dividida(r)=>{if let Some(t)=self.edicion.as_mut(){if let Err(e)=r.and_then(|d|t.aplicar_division(d)){t.aviso(e)}else{self.proyecto.modificado=true;}}}
            Msg::Abierto(Ok(d)) => {
                if let Err(m)=self.antes_de_sustituir(){self.aviso=format!("No pude respaldar el documento anterior. {m}");return;}
                if pagina{
                    self.edicion=match self.intercambiar_pagina(&d){Ok(t)=>t,Err(e)=>{self.aviso=e;return}};
                    let otros=std::mem::take(&mut self.unidad.paginas);
                    self.unidad.reiniciar();
                    self.unidad.paginas=otros;
                    self.proyecto.modificado=true;
                }else{
                    self.edicion=None;self.unidad.reiniciar();self.proyecto=Default::default();
                }
                self.directo=None;self.capas=None;self.catalogo=Default::default(); self.lote=None; self.lote_patron.clear(); self.estudio_base_editada=false;
                self.detalle=Default::default();
                self.tex_orig = Some(textura(ctx, "original", d.im.w, d.im.h, &d.im.rgba));
                self.tex_rec = None; self.tex_dif = None; self.dif_nativa = None; self.aviso.clear();
                if self.muestreo > d.muestreo && d.ruta.extension().and_then(|e|e.to_str()).is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(),"pdf"|"svg"|"svgz")) {
                    self.aviso = format!("Muestreo aplicado {}× de {}× · Límite de tamaño o memoria", d.muestreo,self.muestreo);
                }
                self.texto = None; self.lineas.clear(); self.escrito.clear(); self.pintado_texto = None; self.cambios = 0;
                self.estudio = None; self.en_estudio = false; self.olvidar_lectura_estudio();
                self.doc = Some(std::sync::Arc::new(d)); self.rec = None; self.visor = Default::default(); self.ver_dif = false; self.guardado = None; self.revision = None; self.vista_estudio = Default::default();
            }
            Msg::Zonas(Ok((d,mapa))) => {
                self.directo=Some(directo::Editor::zonas(std::sync::Arc::new(d),mapa));
            }
            Msg::Zonas(Err(e)) | Msg::Abierto(Err(e)) | Msg::Recreado(Err(e)) => self.aviso = e,
            Msg::Recreado(Ok(r)) => {
                if self.rec.is_some() && let Err(m)=self.antes_de_sustituir(){self.aviso=m;return;}
                let d = self.doc.as_ref().unwrap();
                let (dif, n) = trabajo::diferencias(&d.im.rgba, &r.pintado);
                self.tex_rec = Some(textura(ctx, "recreacion", d.im.w, d.im.h, &r.pintado));
                self.poner_diferencias(ctx, d.im.w, d.im.h, dif);
                self.distintos = n; self.aviso = r.aviso.clone().unwrap_or_default(); self.visor.corte = 0.5;
                self.texto = None; self.lineas.clear(); self.escrito.clear(); self.pintado_texto = None; self.cambios = 0;
                self.estudio = None; self.en_estudio = false; self.olvidar_lectura_estudio();
                self.catalogo=Default::default();
                let fiel = matches!(r.escena, Some(trabajo::Escena::Fiel(_)));
                self.rec = Some(r); self.revision = None; self.vista_estudio = Default::default();
                // el texto se empieza a leer ya, en segundo plano: al abrir el Estudio o «Editar texto» suele estar listo
                if fiel { self.leer_para_estudio(); }
                if self.unidad.pendiente.is_none()&&let (Some(t),Some(r))=(&mut self.edicion,&self.rec){
                   if let Err(e)=t.poner_base(&r.pintado,"Recreación"){self.aviso=e}
                   else {t.comparar_ahora();t.aviso(format!("Recreación lista · {} píxeles distintos en la base",miles(n)));self.proyecto.modificado=true;}
                }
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
            Msg::Plantilla(r) => self.aviso=r.unwrap_or_else(|e|e),
            Msg::Datos(Ok(t)) => self.recibir_datos(t),
            Msg::Datos(Err(e)) => self.aviso = e,
            Msg::Lote(r) => { self.progreso = None; self.aviso = match r {
                Ok((res, c)) if res.filas_mal.is_empty() => format!("Lote hecho: {} archivos en «{}».", res.escritos, c.display()),
                Ok((res, c)) => format!("Lote hecho: {} archivos en «{}»; {} filas no cupieron (ver informe-lote.txt).", res.escritos, c.display(), res.filas_mal.len()),
                Err(e) => e }; }
            Msg::Comprobado(inf) => {
                self.progreso = None;
                self.aviso = inf.resumen();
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

    fn poner_diferencias(&mut self, ctx: &egui::Context, w: usize, h: usize, dif: Vec<u8>) {
        let tex = textura(ctx, "diferencias", w, h, &dif);
        self.dif_nativa = (self.ver_dif && tex.resolution() != [w, h]).then_some(dif);
        self.tex_dif = Some(tex);
    }

    /// La capa editable pintada pasa a ser lo que se ve como «Recreación» (y sus diferencias con el Original).
    fn poner_pintado(&mut self, ctx: &egui::Context, px: Vec<u8>) {
        let Some(d) = self.doc.as_ref() else { return };
        if px.len() != d.im.w * d.im.h * 4 { return; }
        let (dif, n) = trabajo::diferencias(&d.im.rgba, &px);
        self.tex_rec = Some(textura(ctx, "recreacion", d.im.w, d.im.h, &px));
        self.poner_diferencias(ctx, d.im.w, d.im.h, dif);
        self.distintos = n; self.pintado_texto = Some(px);
    }

    /// «Editar texto»: carga las fuentes y el lector (la primera vez), lee el texto y monta la capa editable.
    pub fn editar_texto(&mut self, ctx: &egui::Context) {
        let (Some(d), Some(r)) = (self.doc.clone(), self.rec.as_ref()) else { return };
        if self.ocupado.is_some() || self.texto.is_some() { return; }
        // lo que ya se leyó al acabar «Recrear» (si no se usó en el Estudio): solo falta pintarlo
        if let Some((rs, ses)) = self.texto_estudio.take() {
            self.vista_estudio.texto_listo = false;
            self.en_segundo_plano(ctx, "Preparando el texto…", move || { let (_, _, px) = ses.pintar(&rs); Msg::Leido(Ok((rs, ses, px))) });
            return;
        }
        // se está leyendo: se espera a que llegue (sin leerlo dos veces)
        if self.lectura_estudio.is_some() { self.editar_al_leer = true; self.ocupado = Some(("Leyendo el texto…".into(), std::time::Instant::now())); return; }
        let rs0 = self.recursos.clone();
        let (escena, exacta) = (match &r.escena { Some(trabajo::Escena::Fiel(e)) => Some(e.clone()), _ => None }, r.exacta.clone());
        self.en_segundo_plano(ctx, "Leyendo el texto…", move || Msg::Leido((|| {
            let rs = match rs0 { Some(rs) => rs, None => std::sync::Arc::new(trabajo::recursos_texto()?) };
            let e = escena.ok_or("La edición de texto necesita la recreación del motor fiel (no la del motor anterior).")?;
            let ses = trabajo::abrir_sesion(&d, &e, exacta.as_deref(), &rs)?;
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
        if self.ocupado.is_some() || self.texto_pendiente() { return; }
        if self.estudio.is_none() || self.texto.is_some() {
            let (Some(d), Some(r)) = (self.doc.clone(), self.rec.as_ref()) else { return };
            let orig = std::sync::Arc::new(d.im.rgba.clone());
            let mut leer = false;
            let est = if let (Some(ses), Some(rs)) = (self.texto.take(), self.recursos.clone()) {
                self.estudio_base_editada = self.cambios > 0 || ses.todo_editable;
                self.lineas.clear(); self.escrito.clear();
                recrear_estudio::Estudio::nuevo(ses.sc, orig, Some(rs as std::sync::Arc<dyn recrear_estudio::escena::Fuentes>))
            } else if let Some((rs, ses)) = self.texto_estudio.take() {
                recrear_estudio::Estudio::nuevo(ses.sc, orig, Some(rs as std::sync::Arc<dyn recrear_estudio::escena::Fuentes>))
            } else {
                leer = true;
                let Some(trabajo::Escena::Fiel(e)) = &r.escena else { self.aviso = "El Estudio necesita la recreación del motor fiel.".into(); return };
                let mut sc = recrear_texto::editable::EscenaDoc::de(e);
                if let Some(pe) = &r.exacta { sc.poner_exacta(pe); }
                let (f, _) = trabajo::carpetas_texto();
                // También en un lienzo sin OCR se puede escribir con las fuentes instaladas.
                let cat = self.recursos.clone().map(|rs| rs as std::sync::Arc<dyn recrear_estudio::escena::Fuentes>).or_else(|| {
                    let c = recrear_texto::fuentes::Catalogo::cargar(&f).con_sistema();
                    (!c.familias.is_empty()).then(|| std::sync::Arc::new(c) as std::sync::Arc<dyn recrear_estudio::escena::Fuentes>)
                });
                recrear_estudio::Estudio::nuevo(sc, orig, cat)
            };
            self.estudio = Some(est);
            self.vista_estudio = Default::default();
            // sin el texto leído, cada letra es una forma suelta: se lee ahora, sin esperar, y al acabar un clic elige el
            // texto entero (nombre, número, la línea) y un doble clic deja escribir en él
            if leer && self.lectura_estudio.is_none() { self.leer_para_estudio(); }
            if self.lectura_estudio.is_some() { self.vista_estudio.leyendo = true; }
        } else if let (Some(est), true) = (self.estudio.as_ref(), self.texto_estudio.is_some()) {
            // lo leído esperaba a que no hubiera cambios (se cancelaron): ya se puede usar
            if !est.hay_cambios() { let (rs, ses) = self.texto_estudio.take().unwrap(); self.poner_estudio_texto(rs, ses); }
        }
        if let Some(d) = &self.doc { self.vista_estudio.fuentes_pdf.clone_from(&d.fuentes_pdf); }
        self.en_estudio = true;
    }

    /// Lee el texto del documento para el Estudio en segundo plano (como «Editar texto», sin bloquear la ventana).
    fn leer_para_estudio(&mut self) {
        let (Some(d), Some(r)) = (self.doc.clone(), self.rec.as_ref()) else { return };
        let Some(trabajo::Escena::Fiel(e)) = &r.escena else { return };
        if !trabajo::carpetas_texto().0.is_dir() { return; }
        let (e, exacta, rs0) = (e.clone(), r.exacta.clone(), self.recursos.clone());
        let (tx, rx) = mpsc::channel(); let c = self.ctx.clone();
        std::thread::spawn(move || {
            let res = recrear_nucleo::entrada::atrapar(move || -> Result<_, String> {
                let rs = match rs0 { Some(rs) => rs, None => std::sync::Arc::new(trabajo::recursos_texto()?) };
                let ses = trabajo::abrir_sesion(&d, &e, exacta.as_deref(), &rs)?;
                Ok((rs, ses))
            }).unwrap_or_else(|p| Err(format!("falló un paso interno: {}", recrear_nucleo::entrada::texto_panico(&*p))));
            let _ = tx.send(res); if let Some(c) = c { c.request_repaint(); }
        });
        self.lectura_estudio = Some(rx); self.vista_estudio.leyendo = true; self.vista_estudio.texto_listo = false; self.vista_estudio.nota.clear();
    }

    fn olvidar_lectura_estudio(&mut self) {
        self.lectura_estudio = None; self.texto_estudio = None; self.editar_al_leer = false; self.estudio_base_editada = false;
        self.vista_estudio.cerrar_identificador();
        self.vista_estudio.leyendo = false; self.vista_estudio.texto_listo = false; self.vista_estudio.nota.clear();
    }

    /// Lo leído para el Estudio: si no hay cambios en él, pasa a la escena con el texto (sin que se note más que en que un
    /// clic elige el texto entero); si los hay, espera a que se pida con «Usar el texto leído».
    fn recibir_lectura_estudio(&mut self) {
        let Some(rx) = &self.lectura_estudio else { return };
        let Ok(res) = rx.try_recv() else { return };
        self.lectura_estudio = None; self.vista_estudio.leyendo = false;
        let editar = std::mem::take(&mut self.editar_al_leer);
        if editar { self.ocupado = None; }
        match res {
            Err(e) => { self.vista_estudio.nota = format!("No pude leer el texto ({e}): las letras se editan como formas."); if editar { self.aviso = e; } }
            Ok((rs, ses)) => {
                self.recursos = Some(rs.clone());
                if editar {
                    // «Editar texto» esperaba: sigue con lo leído (el Estudio, si se abre luego, lo vuelve a leer)
                    if let Some(c) = self.ctx.clone() { self.texto_estudio = Some((rs, ses)); self.editar_texto(&c); }
                    return;
                }
                if ses.sc.cajas.iter().all(|c| c.del) { self.vista_estudio.nota = "No encontré texto: las letras se editan como formas.".into(); return; }
                match self.estudio.as_ref() {
                    // sin Estudio abierto todavía: se guarda para cuando se abra (o para «Editar texto»)
                    None => self.texto_estudio = Some((rs, ses)),
                    Some(e) if !e.hay_cambios() && e.tx.is_none() => self.poner_estudio_texto(rs, ses),
                    Some(_) => { self.texto_estudio = Some((rs, ses)); self.vista_estudio.texto_listo = true; }
                }
            }
        }
    }

    fn poner_estudio_texto(&mut self, rs: std::sync::Arc<trabajo::Recursos>, ses: trabajo::Sesion) {
        let Some(d) = self.doc.clone() else { return };
        let n = ses.sc.cajas.iter().filter(|c| !c.del).count();
        // El OCR puede terminar mientras se añaden familias locales. Conservarlas
        // en el documento sin alterar los recursos compartidos con otros archivos.
        let mut fuentes: std::sync::Arc<dyn recrear_estudio::escena::Fuentes> = rs;
        if let Some(previo) = self.estudio.as_ref().and_then(|e| e.cat.as_ref()) {
            let locales: Vec<_> = previo.cat().familias.iter()
                .filter(|f| f.licencia == "carpeta local" && fuentes.cat().familia(&f.nombre).is_none())
                .cloned().collect();
            if !locales.is_empty() {
                let mut familias = fuentes.cat().familias.clone();
                familias.extend(locales);
                fuentes = std::sync::Arc::new(recrear_texto::fuentes::Catalogo { familias });
            }
        }
        let est = recrear_estudio::Estudio::nuevo(ses.sc, std::sync::Arc::new(d.im.rgba.clone()), Some(fuentes));
        self.estudio_base_editada = false;
        self.estudio = Some(est); self.vista_estudio.escena_nueva(); self.vista_estudio.texto_listo = false;
        self.vista_estudio.nota = format!("{n} textos: un clic elige el texto entero y un doble clic escribe en él.");
    }
    pub fn estudio(&self) -> Option<&recrear_estudio::Estudio> { self.estudio.as_ref() }
    /// ¿Se está leyendo el texto para el Estudio? (para la prueba)
    pub fn leyendo_estudio(&self) -> bool { self.lectura_estudio.is_some() }
    /// Por dónde va «Afinar contornos», si está en marcha.
    pub fn afinando(&self) -> Option<recrear_nucleo::precision::Progreso> { self.afinado.as_ref().map(|c| c.progreso()) }
    pub fn estudio_mut(&mut self) -> Option<&mut recrear_estudio::Estudio> { self.estudio.as_mut() }
    pub fn vista_estudio(&self) -> &crate::estudio::Vista { &self.vista_estudio }
    pub fn vista_estudio_mut(&mut self) -> &mut crate::estudio::Vista { &mut self.vista_estudio }
    pub fn en_estudio(&self) -> bool { self.en_estudio }
    /// ¿Hay cambios del Estudio guardados con «Listo»? Entonces lo que se exporta sale de su escena.
    fn con_estudio(&self) -> bool { !self.en_estudio && self.estudio.as_ref().is_some_and(|e| self.estudio_base_editada || e.hay_cambios()) }

    /// La prueba original del SVG corresponde a la recreación inicial. Tras editar solo se ha medido el lienzo actual.
    fn comparacion(&self, r: &trabajo::Recreacion) -> (bool, String) {
        if self.pintado_texto.is_some() {
            return (self.distintos == 0, format!("Vista actual · {} píxeles distintos del original", miles(self.distintos)));
        }
        let Some(svg) = r.quedan_svg else {
            return (false, format!("Vista · {} píxeles distintos · SVG sin verificar", miles(self.distintos)));
        };
        if self.distintos == 0 && r.quedan == 0 && svg == 0 {
            let resolucion=self.doc.as_ref().map(|d|format!(" a {} × {} px",miles(d.im.w),miles(d.im.h))).unwrap_or_default();
            (true, format!("✓ Coincidencia exacta{resolucion} · 0 píxeles distintos"))
        } else if self.distintos != svg {
            (false, format!("Píxeles distintos · vista {} · SVG {}", miles(self.distintos), miles(svg)))
        } else {
            (false, format!("{} píxeles distintos del original", miles(self.distintos)))
        }
    }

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
            let color = if !inf.ok() { mal } else if inf.avisos() > 0 { aviso } else { bien };
            ui.label(fuerte(&inf.resumen(), 15.0).color(color));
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
    pub fn corte(&self) -> f32 { self.visor.corte }
    pub fn rect_imagen(&self) -> Rect { self.rect_img }
    pub fn ver_diferencias(&self) -> bool { self.ver_dif }

    /// Lo que hace «Exportar» tras elegir el archivo en el diálogo.
    pub fn exportar_en(&mut self, f: Formato, p: &std::path::Path) -> Result<(), String> {
        let (Some(d), Some(r)) = (&self.doc, &self.rec) else { return Err("Aún no hay recreación.".into()) };
        let estudio = self.estudio.as_ref().filter(|_| self.con_estudio());
        let datos = match f {
            Formato::SvgCurvas => {
                if let Some(est) = estudio {
                    recrear_estudio::svg::svg_curvas(est)?.into_bytes()
                } else if let (Some(t), Some(rs)) = (&self.texto, &self.recursos) {
                    recrear_texto::svg_editable::svg_curvas(&t.sc, &rs.cat)?.into_bytes()
                } else {
                    return Err("Aplica la edición de texto antes de convertir las letras a curvas.".into());
                }
            }
            Formato::Svg | Formato::SvgTexto if estudio.is_some() => recrear_estudio::svg::svg(estudio.unwrap()).into_bytes(),
            // Ctrl+S y el SVG normal deben conservar también los cambios del panel «Editar texto».
            Formato::Svg => match (&self.texto, &self.recursos) {
                (Some(t), Some(rs)) if self.cambios > 0 || t.todo_editable => t.svg(rs).into_bytes(),
                _ => r.svg.clone(),
            },
            Formato::SvgTexto => {
                let (Some(t), Some(rs)) = (&self.texto, &self.recursos) else { return Err("Primero pulsa «Editar texto».".into()) };
                // Convertir todas las cajas puede modificar decenas de miles de píxeles.
                // La conversión solo pertenece al SVG que se exporta, incluso si falla la escritura.
                let mut copia = t.clone();
                copia.todo_a_texto();
                copia.svg(rs).into_bytes()
            }
            Formato::Png => match &self.pintado_texto { Some(px) => trabajo::png_rgba(d.im.w, d.im.h, px)?, None => trabajo::png(d, r)? },
            Formato::Zip => trabajo::zip(d, r).ok_or("Esta recreación no tiene escena editable.")?.1,
        };
        let res = trabajo::guardar(p, &datos);
        match &res { Ok(()) => { self.guardado = Some(p.to_path_buf()); self.aviso = format!("Guardado en «{}».", p.display()); self.comprobar_salida(f, p); } Err(e) => self.aviso = e.clone() }
        res
    }

    /// Las ediciones del panel se aplican en segundo plano. No salir del panel con una versión anterior.
    fn texto_pendiente(&mut self) -> bool {
        if self.texto.is_some() && self.lineas.iter().zip(&self.escrito).any(|(l, s)| &l.texto != s) {
            self.aviso = "Hay texto sin aplicar. Pulsa Ctrl+Intro en el campo antes de continuar.".into();
            return true;
        }
        false
    }

    fn exportar(&mut self, f: Formato) {
        if self.texto_pendiente() { return; }
        let Some(d) = &self.doc else { return };
        let base = std::path::Path::new(&d.nombre).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or("recreacion".into());
        let (nombre, filtro, ext) = match f {
            Formato::Svg => (format!("{base}-recreacion.svg"), "SVG", "svg"),
            Formato::Png => (format!("{base}-recreacion.png"), "PNG", "png"),
            Formato::Zip => (recrear_nucleo::exportar::nombre_zip(&d.nombre), "ZIP", "zip"),
            Formato::SvgTexto => (format!("{base}-texto-editable.svg"), "SVG", "svg"),
            Formato::SvgCurvas => (format!("{base}-curvas.svg"), "SVG", "svg"),
        };
        if let Some(p) = rfd::FileDialog::new().set_file_name(nombre).add_filter(filtro, &[ext]).save_file() {
            // exportar corre en este hilo: un fallo interno se avisa en vez de cerrar la ventana (y perder lo hecho)
            match recrear_nucleo::entrada::atrapar(|| self.exportar_en(f, &p)) {
                Ok(Ok(())) => {}
                Ok(Err(e)) => self.aviso = e,
                Err(e) => self.aviso = format!("No pude exportar por un fallo interno ({}). Lo demás sigue como estaba.", recrear_nucleo::entrada::texto_panico(&*e)),
            }
        }
    }

    /// «Afinar contornos» en marcha: por dónde va (ronda, parte de la ronda y lo que le falta a ese ritmo) y cómo va (los
    /// píxeles que no coinciden, al empezar y ahora), con «Detener» y el tope, que solo pone quien lo usa.
    fn panel_afinado(&mut self, ui: &mut egui::Ui, zona: Rect, ctl: &recrear_nucleo::precision::Control) {
        let p = ctl.progreso();
        let flojo = ui.visuals().weak_text_color();
        // un recuadro que mide lo que lleva dentro, centrado en la imagen
        egui::Area::new(egui::Id::unique("panel_afinado")).order(egui::Order::Foreground).pivot(egui::Align2::CENTER_CENTER).fixed_pos(zona.center()).show(ui.ctx(), |ui| {
            egui::Frame::popup(ui.style()).inner_margin(egui::Margin::symmetric(20, 16)).corner_radius(14).show(ui, |ui| {
                ui.set_width((zona.width()-48.).clamp(290.,500.));
                ui.horizontal(|ui| {
                    ui.spinner();
                    let que = if p.fase == 1 { "Corrección exacta de lo que queda…".to_string() } else if p.parando { "Deteniendo…".to_string() }
                        else if p.ronda == 0 { "Afinando contornos: preparando…".to_string() } else { format!("Afinando contornos · ronda {} (12 como mucho)", p.ronda) };
                    ui.label(fuerte(&que, 15.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.label(RichText::new(reloj(p.ms)).color(flojo)); });
                });
                ui.add_space(8.0);
                ui.add(egui::ProgressBar::new(if p.fase == 1 { 1.0 } else { p.parte() as f32 }).desired_height(10.0).corner_radius(5));
                ui.add_space(4.0);
                if p.fase == 0 && p.ronda > 0 {
                    let falta_txt = match p.falta_ronda_ms() { Some(f) => format!("le falta {} a este ritmo", falta(f)), None => "calculando lo que falta…".into() };
                    ui.label(format!("{} % de la ronda  ·  {falta_txt}", (100.0 * p.parte()).floor()));
                }
                if let Some(m)=self.rendimiento.observar(&p) {
                    ui.label(RichText::new(m).size(12.5).color(flojo)).on_hover_text("Tiempo de CPU de Recrear, incluida la interfaz, dividido entre el tiempo real y los procesadores lógicos disponibles. Puede fluctuar por la resolución del reloj.");
                }
                if p.malos0 > 0 {
                    let ahora = p.malos_ahora();
                    let baja = 100.0 * (p.malos0 - ahora.min(p.malos0)) as f64 / p.malos0 as f64;
                    ui.label(format!("Píxeles que no coinciden: {} al empezar → {} ahora (−{} %)", miles(p.malos0), miles(ahora), format!("{baja:.1}").replace('.', ",")));
                    ui.label(RichText::new(format!("{} nodos movidos  ·  {} de {} tandas de esta ronda ({} nodos)", miles(p.movidos), miles(p.hechas), miles(p.tandas), miles(p.nodos))).color(flojo).size(12.5));
                } else { ui.label(RichText::new("Midiendo lo que no coincide…").color(flojo)); }
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    let b = egui::Button::new("Detener y quedarme con lo afinado").min_size(egui::vec2(0.0, 30.0));
                    if ui.add_enabled(p.fase == 0 && !p.parando, b).on_hover_text("Lo afinado hasta ahora se queda; la corrección exacta deja igualmente la recreación idéntica al Original (Esc).").clicked()
                        || (p.fase == 0 && ui.input(|i| i.key_pressed(egui::Key::Escape))) {
                        ctl.cancelar.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let antes = self.tope_afinado;
                        egui::ComboBox::from_id_salt("tope_afinado").selected_text(TOPES.iter().find(|t| t.0 == self.tope_afinado).map_or("Sin tope", |t| t.1)).width(96.0).show_ui(ui, |ui| {
                            for (v, n) in TOPES { ui.selectable_value(&mut self.tope_afinado, v, n); }
                        }).response.on_hover_text("Parar solo al llegar a este tiempo desde que empezó. Sin tope, sigue hasta acabar o hasta que pulses «Detener».");
                        ui.label("Tope:");
                        if self.tope_afinado != antes { ctl.poner_tope(self.tope_afinado.map(|m| m as f64 * 60.0)); }
                    });
                });
            });
        });
    }

    /// El menú «•••»: lo que no hace falta a cada rato.
    fn menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let libre = self.ocupado.is_none();
        if ui.add_enabled(libre, egui::Button::new("Abrir otra imagen…").shortcut_text("Ctrl+O")).clicked() { ui.close(); self.elegir(ctx); }
        if ui.add_enabled(libre,egui::Button::new("Abrir PNG por valores RGB…")).on_hover_text("Conserva los valores numéricos del PNG RGB de 8 bits sin convertir el perfil ICC. El aspecto puede cambiar si el original no está en sRGB.").clicked(){
            ui.close();
            if let Some(p)=rfd::FileDialog::new().set_title("PNG RGB opaco de 8 bits sin conversión de color").add_filter("PNG",&["png"]).pick_file(){
                self.abrir_rgb(ctx,p);
            }
        }
        ui.separator();
        if cfg!(feature="solo-capas") {
            ui.label("Objetos y regiones · PDF y SVG a 1×");
            ui.weak(format!("Recrear {}",env!("CARGO_PKG_VERSION")));
            return;
        }
        ui.add_enabled_ui(libre, |ui| {
            ui.horizontal(|ui| {
                ui.label("PDF y SVG");
                for n in [1,2,4,8] {
                    ui.selectable_value(&mut self.muestreo, n, format!("{n}×")).on_hover_text(
                        "Al abrir un archivo o pasar de página. Dibuja a más resolución y reduce por área. El tamaño final no cambia.");
                }
            });
            if let Some(d) = self.doc.as_ref().filter(|d| d.nativa.is_some() || d.ruta.extension().and_then(|e|e.to_str()).is_some_and(|e|matches!(e.to_ascii_lowercase().as_str(),"pdf"|"svg"|"svgz"))) {
                let (nivel,pagina,ruta)=(self.muestreo,d.pagina,d.ruta.clone());
                if nivel != d.muestreo && self.rec.is_none() && self.texto.is_none() && self.estudio.is_none() {
                    if ui.button(format!("Redibujar a {nivel}×")).clicked() {
                        ui.close();
                        if ruta.as_os_str().is_empty() && let Some(n)=&d.nativa{
                            let (nombre,b)=(d.nombre.clone(),n.original().to_vec());
                            self.en_segundo_plano(ctx,"Dibujando…",move||Msg::Abierto(trabajo::abrir_bytes_nivel(&nombre,&b,pagina,nivel)));
                        }else{
                            self.en_segundo_plano(ctx, "Dibujando…", move || Msg::Abierto(trabajo::abrir_nivel(&ruta,pagina,nivel)));
                        }
                    }
                } else {
                    ui.weak(format!("Página actual {}× · Próxima apertura {nivel}×",d.muestreo));
                }
            }
        });
        if let Some(d)=self.doc.clone().filter(|d|d.im.w*d.im.h<=1_250_000){
            ui.menu_button("Exportar SVG a otra escala…",|ui|{
                let (w,h)=(d.im.w,d.im.h);
                let mut ancho=if self.ancho_bordes==0 {2*w} else {self.ancho_bordes.min(2*w)};
                ui.label("Bordes estimados a partir de la entrada sobre blanco.");
                ui.label("Para ilustraciones. Puede cambiar los colores del borde.");
                ui.horizontal(|ui|{
                    ui.label("Ancho");
                    if ui.add(egui::DragValue::new(&mut ancho).range(1..=2*w).suffix(" px")).changed(){self.ancho_bordes=ancho;}
                    if ui.button("2×").clicked(){ancho=w*2;self.ancho_bordes=0;}
                });
                let alto=((h*ancho+w/2)/w).max(1);
                if ui.add_enabled(libre,egui::Button::new(format!("Guardar copia de {ancho} × {alto} px…"))).clicked(){
                    ui.close();
                    if let Some(destino)=rfd::FileDialog::new().set_file_name(format!("bordes-{ancho}x{alto}.svg")).add_filter("SVG",&["svg"]).save_file(){
                        self.en_segundo_plano(ctx,"Estimando bordes…",move||Msg::Plantilla((||{
                            let svg=crate::bordes::svg_escala(&d.im.rgba,w,h,ancho)?;
                            crate::nativa::guardar_copia(&destino,&svg)?;
                            Ok(format!("SVG de {ancho} × {alto} px guardado en {}",destino.display()))
                        })()));
                    }
                }
            });
        }
        if let Some(d)=self.doc.as_ref().filter(|d| d.im.premul.is_some()) {
            if ui.add_enabled(libre,egui::Button::new("Exportar capa original con alfa…")).on_hover_text("PNG antes de mezclar con blanco, sin ediciones. Conserva la cobertura de la entrada.").clicked(){
                ui.close();
                if let Some(p)=rfd::FileDialog::new().set_file_name("capa-original.png").add_filter("PNG",&["png"]).save_file(){
                    self.aviso=trabajo::png_transparente(&d.im).and_then(|png|crate::nativa::guardar_copia(&p,&png))
                        .map(|_|format!("Capa guardada en {}",p.display())).unwrap_or_else(|e|e);
                }
            }
        }
        if ui.add_enabled(libre && self.doc.is_some(),egui::Button::new("Estimar plantilla común…"))
            .on_hover_text("Selecciona de 3 a 9 capturas del mismo tamaño, con la misma escala y sin rotación. Se alinean hasta 16 px con la primera. Los píxeles sin mayoría quedan transparentes. Un elemento repetido puede quedar en la estimación.")
            .clicked(){
            ui.close();
            if let Some(archivos)=rfd::FileDialog::new().set_title("Selecciona de 3 a 9 versiones").add_filter("Imágenes",trabajo::EXTENSIONES).pick_files(){
                if let Some(destino)=rfd::FileDialog::new().set_file_name("plantilla-estimada.png").add_filter("PNG",&["png"]).save_file(){
                    self.en_segundo_plano(ctx,"Alineando versiones…",move||Msg::Plantilla((||{
                        let f=crate::plantilla::cargar(&archivos)?;
                        let png=trabajo::png_rgba(f.w,f.h,&f.rgba)?;
                        crate::nativa::guardar_copia(&destino,&png)?;
                        Ok(format!("Plantilla estimada · {} píxeles sin mayoría · {}", f.sin_acuerdo,destino.display()))
                    })()));
                }
            }
        }
        let mut zonas = self.motor.es_particion();
        if ui.add_enabled(libre, egui::Checkbox::new(&mut zonas, "Contornos por color")).on_hover_text("SVG con zonas independientes y sin capa de corrección. En fotografías puede generar numerosas piezas de un píxel. Hasta 4 millones de píxeles.").changed() {
            self.motor = if zonas { Motor::Contornos } else { Motor::Fiel };
        }
        if zonas {
            let mut tintas = self.motor == Motor::Paleta;
            if ui.add_enabled(libre,egui::Checkbox::new(&mut tintas,"Agrupar por tinta")).on_hover_text("Para fotos grandes. Los tonos repetidos comparten un trazado sin alterar el color. Mover un grupo puede afectar partes distantes. Hasta 5 millones de píxeles.").changed() {
                self.motor=if tintas { Motor::Paleta } else { Motor::Contornos };
            }
            let mut unir = self.motor == Motor::Compacto;
            if ui.add_enabled(libre && !tintas,egui::Checkbox::new(&mut unir,"Unir detalles aislados")).on_hover_text("Fusiona las piezas de un píxel con un vecino. Reduce trazados y puede cambiar el color.").changed() {
                self.motor=if unir { Motor::Compacto } else { Motor::Contornos };
            }
        }
        let mut afinar = !zonas && self.modo == Modo::Afinada;
        if ui.add_enabled(libre && !zonas, egui::Checkbox::new(&mut afinar, "Afinar contornos (más lento)")).on_hover_text("Ajusta cada forma al borde real antes de corregir: menos píxeles en la capa de corrección.").changed() {
            self.modo = if afinar { Modo::Afinada } else { Modo::Exacta };
        }
        let mut planas = self.motor == Motor::Planas;
        let mut regiones = self.motor == Motor::Regiones;
        if ui.add_enabled(libre, egui::Checkbox::new(&mut regiones, "Regiones de color")).on_hover_text("Agrupa tonos vecinos en formas editables con bordes de píxel. Útil para fotografías e ilustraciones con muchos colores. La capa de corrección conserva el detalle fino. Hasta 4 megapíxeles.").changed() { self.motor = if regiones { Motor::Regiones } else { Motor::Fiel }; }
        if ui.add_enabled(libre, egui::Checkbox::new(&mut planas, "Tintas planas")).changed() { self.motor = if planas { Motor::Planas } else { Motor::Fiel }; }
        let mut ant = self.motor == Motor::Anterior;
        if ui.add_enabled(libre, egui::Checkbox::new(&mut ant, "Motor anterior")).on_hover_text("Círculos, elipses, rectángulos y arcos medidos, como el motor anterior de la app web.").changed() { self.motor = if ant { Motor::Anterior } else { Motor::Fiel }; }
        let mut sin = self.motor.es_particion() || self.modo == Modo::Formas;
        if ui.add_enabled(libre && !self.motor.es_particion(), egui::Checkbox::new(&mut sin, "Solo formas, sin corrección")).on_hover_text("Exporta las formas sin aplicar una capa de corrección.").changed() { self.modo = if sin { Modo::Formas } else { Modo::Exacta }; }
        ui.separator();
        ui.add_enabled(self.rec.is_some(), egui::Checkbox::new(&mut self.ver_dif, "Ver diferencias")).on_hover_text(trabajo::AYUDA_DIFERENCIAS);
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
        let g = recrear_nucleo::comparar::instalado().map(|n| format!("Comparador · {n}")).unwrap_or_else(|| "Comparaciones en el procesador".into());
        ui.label(RichText::new(g).size(11.5).color(ui.visuals().weak_text_color()));
        ui.label(RichText::new(format!("Recrear {}", env!("CARGO_PKG_VERSION"))).size(11.5).color(ui.visuals().weak_text_color()));
    }

    /// La vista de la imagen. Con recreación: la barra de comparar (izquierda Original, derecha Recreación).
    fn vista(&mut self, ui: &mut egui::Ui, zona: Rect) {
        let Some(t0) = self.tex_orig.clone() else { return };
        let Some(d)=self.doc.as_ref() else {return};
        let dims=[d.im.w,d.im.h];
        let tam = egui::vec2(d.im.w as f32,d.im.h as f32);
        let Some((zona, r)) = self.visor.navegar(ui, zona, tam, self.rec.is_some(), &mut self.ver_dif) else {return};
        let visible = r.intersect(zona);
        if !visible.is_positive() { return; }
        self.rect_img = r;
        let nativo = self.visor.pixeles;
        let pintor = ui.painter_at(zona);
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        // tablero sutil bajo la imagen para ver su borde
        pintor.rect_stroke(r.expand(0.5), 0, Stroke::new(1.0, ui.visuals().weak_text_color().gamma_multiply(0.25)), StrokeKind::Outside);
        let Some(trec) = (if self.ver_dif { self.tex_dif.clone() } else { self.tex_rec.clone() }) else {
            self.detalle[0].pintar(&pintor,r,zona,&t0,dims,&d.im.rgba,nativo);
            return;
        };
        let x = visible.left() + visible.width() * self.visor.corte;
        let izq = Rect::from_min_max(r.min, Pos2::new(x, r.max.y)); let der = Rect::from_min_max(Pos2::new(x, r.min.y), r.max);
        self.detalle[0].pintar(&pintor.with_clip_rect(izq.intersect(zona)),r,zona,&t0,dims,&d.im.rgba,nativo);
        let derecha=pintor.with_clip_rect(der.intersect(zona));
        let pintado = self.pintado_texto.as_deref().or_else(|| self.rec.as_ref().map(|r| r.pintado.as_slice()));
        let pixeles = if self.ver_dif {
            // Al activar la vista después de recrear, recuperar el mapa completo
            // una sola vez. El zoom y el desplazamiento reutilizan sus píxeles.
            if trec.resolution() != dims && self.dif_nativa.is_none()
                && let Some(px) = pintado
            {
                self.dif_nativa = Some(trabajo::diferencias(&d.im.rgba, px).0);
            }
            self.dif_nativa.as_deref()
        } else {
            self.dif_nativa = None;
            pintado
        };
        if let Some(pixels) = pixeles {
            self.detalle[1].pintar(&derecha,r,zona,&trec,dims,pixels,nativo);
        } else {
            derecha.image(trec.id(),r,uv,Color32::WHITE);
        }
        self.visor.inspeccionar(ui, &pintor, r, visible, dims, &d.im.rgba, pintado);
        // Mantén el recorte, sin tapar la medición con el asa del divisor.
        if self.visor.midiendo() { return; }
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
        let caben = visible.width() >= 200.0 && visible.height() > 70.;
        if caben && x - visible.left() > 98. { etiqueta("Original", Pos2::new(r.left().max(zona.left()) + 10.0, top), false); }
        if caben && visible.right() - x > 114. { etiqueta(if self.ver_dif { "Diferencias" } else { "Recreación" }, Pos2::new(r.right().min(zona.right()) - 10.0, top), true); }
    }
}

impl App {
    /// El panel del texto: una fila por caja, con su texto para cambiarlo y la fuente con la que se recrea.
    fn panel_texto(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, libre: bool) {
        let flojo = ui.visuals().weak_text_color();
        let mut cambiar = None;
        egui::Panel::right("texto").resizable(true).default_size(340.0).frame(egui::Frame::new().fill(ui.visuals().window_fill).inner_margin(egui::Margin::symmetric(14, 12))).show(ui, |ui| {
            ui.label(fuerte("Texto", 16.0));
            if let (Some(d), Some(ses)) = (&self.doc, &self.texto) {
                ui.label(RichText::new(if ses.pdf_directo { "Texto del PDF cotejado con la imagen" } else { "Texto reconocido en la imagen · OCR" }).size(12.5).color(flojo));
                ui.label(RichText::new("Las fuentes de edición pueden ser sustitutas. Varias familias pueden verse iguales.").size(12.5).color(flojo));
                if !d.fuentes_pdf.is_empty() {
                    ui.collapsing(format!("Fuentes del PDF ({})", d.fuentes_pdf.len()), |ui| {
                        ui.label("Nombres declarados en esta página. La fuente usada para editar puede ser una sustituta.");
                        egui::ScrollArea::vertical().id_salt("fuentes-pagina").max_height(115.0).show(ui, |ui| {
                            for f in &d.fuentes_pdf { ui.label(egui::RichText::new(f).strong()); }
                        });
                    });
                }
            }
            ui.label(RichText::new("Pulsa Intro para aplicar el cambio. En campos de varias líneas usa Ctrl+Intro.").color(flojo).size(12.5));
            ui.add_space(4.0);
            egui::CollapsingHeader::new("Lotes: un documento por fila de datos").id_salt("lotes").show(ui, |ui| { self.panel_lotes(ui, ctx, libre); });
            ui.add_space(6.0);
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                for (i, l) in self.lineas.iter().enumerate() {
                    let Some(buf) = self.escrito.get_mut(i) else { continue };
                    let multi = l.texto.contains('\n') || l.texto.chars().count() > 60;
                    let campo = if multi { egui::TextEdit::multiline(buf).desired_rows(2) } else { egui::TextEdit::singleline(buf) };
                    let r = ui.add_enabled(libre, campo.desired_width(f32::INFINITY).id_salt(("caja", i))).accessible_name(format!("Texto de la caja {}", i + 1));
                    let confirmar = r.has_focus() && ui.input_mut(|k| k.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter));
                    if confirmar { r.surrender_focus(); }
                    let intro = r.lost_focus() && ui.input(|k| k.key_pressed(egui::Key::Enter));
                    if (confirmar || intro) && *buf != l.texto { cambiar = Some((i, buf.clone())); }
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
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {self.interfaz(ui)}
}
impl App {
    pub(crate) fn interfaz(&mut self,ui:&mut egui::Ui){
        let ctx = ui.ctx().clone();
        if !self.preparado { fuentes(&ctx); estilo(&ctx); self.preparado = true; self.ctx = Some(ctx.clone()); }
        self.recibir(&ctx);
        self.recibir_lectura_estudio();
        if let Some(p) = self.inicial.take() { self.abrir_ruta(&ctx, p); }
        self.inicio_proyecto(ui,&ctx);
        if !self.interfaz_unica(ui,&ctx){self.contenido(ui,&ctx);}

        self.fin_proyecto(&ctx);
        self.piloto.ventana(&ctx,self.revision.as_ref().and_then(|r|r.as_ref().ok()));
    }
}
impl App {
    fn contenido(&mut self, ui:&mut egui::Ui, ctx:&egui::Context){
        let ctx=ctx.clone();
        if let Some(editor)=&mut self.capas {
            if editor.ui(ui) { self.capas=None; }
            return;
        }
        if let (Some(editor),Some(d),Some(tex))=(&mut self.directo,&self.doc,&self.tex_orig) {
            let referencia=if editor.es_zonas(){ self.tex_rec.as_ref().unwrap_or(tex) }else{tex};
            if editor.ui(ui,d.clone(),referencia) { self.directo=None; }
            return;
        }
        // No sustituir el documento que se está editando sin aplicar o descartar sus cambios.
        let abrir = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::O));
        let soltado = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()));
        if self.en_estudio && (abrir || soltado.is_some()) {
            self.vista_estudio.nota = "Pulsa Listo o Cancelar antes de abrir otra imagen.".into();
        } else if let Some(p) = soltado { self.abrir_ruta(&ctx, p); }
        else if abrir { self.elegir(&ctx); }
        let encima = ctx.input(|i| !i.raw.hovered_files.is_empty());
        let libre = self.ocupado.is_none();
        // atajos
        if libre && let Some(d)=&self.doc && self.rec.is_none() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)) {
            if cfg!(feature="solo-capas"){self.capas=Some(capas_ui::Editor::abrir(d.clone()));return}
            self.recrear(&ctx);
        }
        let guardar = libre && self.rec.is_some() && !self.vista_estudio.identificando() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::E));
        if guardar && !self.en_estudio { self.exportar(Formato::Svg); }
        let acento = if ui.visuals().dark_mode { ACENTO_OSCURO } else { ACENTO };
        let flojo = ui.visuals().weak_text_color();

        if self.en_estudio {
            if let Some(mut est) = self.estudio.take() {
                let mut usar_texto = false;
                // El inspector confirma al perder el foco. Primero aplicar y devolver la escena, luego exportar.
                if guardar { ctx.memory_mut(|m| { if let Some(id) = m.focused() { m.surrender_focus(id); } }); }
                let mut acc = self.vista_estudio.ui(ui, &mut est);
                self.panel_catalogo(&ctx,&mut est);
                if guardar && matches!(acc, crate::estudio::Accion::Nada) { acc = crate::estudio::Accion::Listo; }
                let exportar = guardar && matches!(acc, crate::estudio::Accion::Listo);
                match acc {
                    crate::estudio::Accion::Nada => {}
                    crate::estudio::Accion::Listo => {
                        est.confirmar(); est.repintar(); self.en_estudio = false;
                        let px = est.lienzo.px.clone(); self.poner_pintado(&ctx, px); self.unificar_base();
                        self.aviso = if self.estudio_base_editada || est.hay_cambios() { "Cambios aplicados. Puedes exportarlos en SVG o PNG.".into() } else { String::new() };
                    }
                    crate::estudio::Accion::Cancelar => { est.cancelar(); est.repintar(); self.en_estudio = false; }
                    crate::estudio::Accion::UsarTexto => { usar_texto = true; }
                }
                self.estudio = Some(est);
                if exportar { self.exportar(Formato::Svg); }
                if usar_texto { if let Some((rs, ses)) = self.texto_estudio.take() { self.poner_estudio_texto(rs, ses); } }
            }
            return;
        }

        self.panel_revision(&ctx);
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
                    if ui.available_width()>315. && crate::capas::solapes::optico_disponible() {
                        capas_ui::boton_analisis_optico(ui, &mut self.aviso);
                    }
                    if !cfg!(feature="solo-capas") && let Some(doc)=&self.doc && ui.add_enabled(self.ocupado.is_none(), egui::Button::new("Capas · PSD"))
                        .on_hover_text("Separar la página original por objetos o por regiones de color. Las ediciones de Estudio se conservan aparte.").clicked() {
                        self.capas=Some(capas_ui::Editor::abrir(doc.clone()));
                    }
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
            let pie_estrecho = self.rec.is_some() && total.width() < 880.0;
            let alto_pie = if pie_estrecho { 136.0 } else { 84.0 };
            let zona = Rect::from_min_max(total.min, Pos2::new(total.max.x, total.max.y - alto_pie));
            self.vista(ui, zona);
            if encima { ui.painter().rect_stroke(zona, 14, Stroke::new(2.0, acento), StrokeKind::Inside); }
            if let (Some(_), Some(ctl)) = (&self.ocupado, self.afinado.clone()) {
                self.panel_afinado(ui, zona, &ctl);
                ctx.request_repaint_after(std::time::Duration::from_millis(250));
            } else if let Some((t, t0)) = &self.ocupado {
                let avance = self.progreso.as_ref().map(|(h,n)| (h.load(std::sync::atomic::Ordering::Relaxed), *n));
                progreso::mostrar(ui, zona, t, avance, t0.elapsed().as_secs_f32());
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            }
            let pie = Rect::from_min_max(Pos2::new(total.min.x, total.max.y - alto_pie + 12.0), total.max);
            ui.scope_builder(egui::UiBuilder::new().max_rect(pie).layout(egui::Layout::top_down(egui::Align::Center)), |ui| {
                match &self.rec {
                    None => {
                        if cfg!(feature="solo-capas") {
                            if let Some(d)=&self.doc {
                                let b=egui::Button::new(fuerte(if d.capas_psd.is_some() {"Abrir capas"} else {"Recrear por capas"},17.).color(Color32::WHITE)).fill(acento).min_size(egui::vec2(216.,46.)).corner_radius(23);
                                if ui.add_enabled(libre,b).clicked(){self.capas=Some(capas_ui::Editor::abrir(d.clone()));}
                            }
                            if !self.aviso.is_empty(){ui.label(&self.aviso);}
                            return;
                        }
                        let b = egui::Button::new(fuerte("Recrear", 17.0).color(Color32::WHITE)).fill(acento).min_size(egui::vec2(200.0, 46.0)).corner_radius(23);
                        if self.doc.as_ref().is_some_and(|d|d.nativa.is_some()) {
                            ui.columns(2,|u|{
                                u[0].with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                                    if ui.add_enabled(libre,egui::Button::new("Editar original en copia").min_size(egui::vec2(172.,44.))).on_hover_text("Editar texto PDF o mover objetos SVG antes de rasterizar").clicked(){
                                        self.directo=Some(directo::Editor::abrir(self.doc.as_ref().unwrap().clone()));
                                    }
                                });
                                if u[1].add_enabled(libre,b).on_hover_text("Recrear desde la imagen").clicked(){self.recrear(&ctx);}
                            });
                        } else if ui.add_enabled(libre, b).on_hover_text("Intro").clicked() { self.recrear(&ctx); }
                        if !self.aviso.is_empty() { ui.label(RichText::new(&self.aviso).color(ui.visuals().error_fg_color).size(13.0)); }
                    }
                    Some(r) => {
                        let (identica, linea) = self.comparacion(r);
                        let base = if self.pintado_texto.is_some() { "Base · " } else { "" };
                        let mut detalle = format!("{base}Solo formas · {} %  ·  {} piezas", pct(r.nota_formas), miles(r.piezas));
                        if r.corregidos > 0 { detalle.push_str(&format!("  ·  {} px de corrección", miles(r.corregidos))); }
                        detalle.push_str(&format!("  ·  {}", segundos(r.ms)));
                        let mut abrir_revision = false; let mut exportar = None; let mut editar = false; let mut estudio = false; let mut mover = false;
                        let resultado = |ui: &mut egui::Ui| {
                            ui.vertical(|ui| {
                                if !pie_estrecho { ui.set_max_width((total.width() - 410.0).max(100.0)); }
                                ui.spacing_mut().item_spacing.y = 4.0;
                                ui.add(egui::Label::new(fuerte(&linea, 15.5).color(if identica { BIEN } else { ui.visuals().text_color() })).truncate()).on_hover_text(&linea);
                                ui.add(egui::Label::new(RichText::new(&detalle).color(flojo).size(12.5)).truncate()).on_hover_text(format!("{detalle}\nEl porcentaje mide la coincidencia de las formas antes de corregir. La corrección por píxel puede verse en el SVG al ampliarlo. El zoom suaviza solo la vista."));
                                if !self.aviso.is_empty() { ui.add(egui::Label::new(RichText::new(&self.aviso).color(flojo).size(12.0)).truncate()).on_hover_text(&self.aviso); }
                            });
                        };
                        if pie_estrecho { resultado(ui); }
                        ui.horizontal(|ui| {
                            if !pie_estrecho { resultado(ui); }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let b = ui.add_enabled(libre, egui::Button::new(fuerte("Exportar", 15.0).color(Color32::WHITE)).fill(acento).min_size(egui::vec2(132.0, 40.0)).corner_radius(20));
                                let con_estudio = self.con_estudio();
                                let hay_texto = self.texto.is_some() || con_estudio;
                                let editada = con_estudio || self.texto.as_ref().is_some_and(|t| t.todo_editable || self.cambios > 0);
                                if r.motor.es_particion(){
                                    let accion = if r.motor==Motor::Paleta {"Mover tintas"} else {"Mover zonas"};
                                    mover=ui.add_enabled(libre,egui::Button::new(fuerte(accion,15.0)).min_size(egui::vec2(128.0,40.0)).corner_radius(20)).clicked();
                                } else {
                                if ui.add_enabled(libre && matches!(r.escena, Some(trabajo::Escena::Fiel(_))), egui::Button::new(fuerte("Estudio", 15.0)).min_size(egui::vec2(112.0, 40.0)).corner_radius(20))
                                    .on_hover_text("Mover, borrar o cambiar de color las piezas y escribir textos, con deshacer.").clicked() { estudio = true; }
                                if !hay_texto && ui.add_enabled(libre && matches!(r.escena, Some(trabajo::Escena::Fiel(_))), egui::Button::new(fuerte("Editar texto", 15.0)).min_size(egui::vec2(132.0, 40.0)).corner_radius(20))
                                    .on_hover_text("Lee el texto de la imagen para cambiarlo en su misma fuente.").clicked() { editar = true; }
                                }
                                egui::Popup::menu(&b).show(|ui| {
                                    ui.set_min_width(230.0);
                                    if self.revision.is_some() && ui.button("Ver última revisión").clicked() { abrir_revision = true; }
                                    if self.texto.is_some() && ui.button("SVG con texto editable (.svg)").on_hover_text("Convierte todas las cajas en texto en una copia. El dibujo de las letras puede variar. La vista y el PNG conservan los cambios locales.").clicked() { exportar = Some(Formato::SvgTexto); }
                                    if editada && ui.button("SVG con letras en curvas (.svg)")
                                        .on_hover_text("Dibuja los contornos de las letras editadas sin depender de las fuentes del destinatario. Las letras dejan de ser texto en esta copia.")
                                        .clicked() { exportar = Some(Formato::SvgCurvas); }
                                    let svg = if editada { "SVG de la edición (.svg)" } else if identica { "SVG idéntico (.svg)" } else { "Recreación (.svg)" };
                                    if ui.button(svg).clicked() { exportar = Some(Formato::Svg); }
                                    if ui.button("Imagen (.png)").clicked() { exportar = Some(Formato::Png); }
                                    let zip = if editada { "Paquete base sin cambios (.zip)" } else { "Paquete editable (.zip)" };
                                    if ui.add_enabled(r.escena.is_some(), egui::Button::new(zip)).on_hover_text("Escena original de la recreación, antes de editar.").clicked() { exportar = Some(Formato::Zip); }
                                });
                            });
                        });
                        if mover {
                            if let Some(trabajo::Escena::Contornos{mapa,..})=&r.escena {
                                let (datos,mapa)=(r.svg.clone(),mapa.clone());
                                self.en_segundo_plano(&ctx,"Preparando zonas…",move || Msg::Zonas(
                                    trabajo::abrir_bytes_nivel("zonas.svg",&datos,0,1).and_then(|d|{
                                        if d.nativa.is_none() || d.im.w*d.im.h!=mapa.len() {
                                            return Err("No se pudo abrir el SVG por zonas. Puedes guardarlo desde Exportar.".into())
                                        }
                                        Ok((d,mapa))
                                    })
                                ));
                            }
                        }
                        if abrir_revision { self.mostrar_revision = true; }
                        if let Some(f) = exportar { self.exportar(f); }
                        if editar { self.editar_texto(&ctx); }
                        if estudio { self.abrir_estudio(); }
                    }
                }
            });
        });
    }
}
