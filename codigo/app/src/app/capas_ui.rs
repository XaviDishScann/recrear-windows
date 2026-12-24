//! Vista de capas independiente del OCR y de los motores de texto.
mod proyecto;
mod guia;
use super::{ACENTO, fuerte, miles, textura};
use crate::{
    capas::{Capa, MAX_CAPAS, MedicionBordes, Metodo, Plano, Propuesta},
    nativa, trabajo,
};
use eframe::egui::{self, Color32, Sense, Vec2};
use std::{
    sync::{Arc, mpsc},
    time::Duration,
};

enum Resultado {
    Plano(Plano),
    Vista(Propuesta),
    Archivo(String, bool),
    Medicion(String, MedicionBordes,Vec<u8>),
    Uniones(Vec<crate::capas::uniones::Union>),
}
type Tarea = Result<Resultado, String>;

pub(super) fn boton_analisis_optico(ui: &mut egui::Ui, aviso: &mut String) {
    if ui.button("Análisis óptico · 8 fases…")
        .on_hover_text("Elige una imagen en una ventana independiente para revisar las ocho fases del análisis local.")
        .clicked()
        && let Err(e) = crate::capas::solapes::abrir_analisis_optico()
    {
        *aviso = e;
    }
}

struct Historial {
    capas: Vec<Capa>,
    activa: usize,
}

/// Doble trazo sobre la copia de pantalla. El lado claro pertenece a la capa
/// superior, salvo en la selección, que siempre lleva el trazo amarillo.
fn pintar_limites(px: &mut [u8], mapa: &[u8], w: usize, activa: usize, paso: usize) {
    let seleccion = (activa + 1) as u8;
    for (y, fila) in px.chunks_exact_mut(w * 4).enumerate() {
        let inicio = y * w;
        for (x, pixel) in fila.chunks_exact_mut(4).enumerate() {
            let i = inicio + x;
            let capa = mapa[i];
            let mirar = |d: usize| {
                let dy = d * w;
                [
                    if x >= d { mapa[i - d] } else { capa },
                    if x + d < w { mapa[i + d] } else { capa },
                    if i >= dy { mapa[i - dy] } else { capa },
                    if i + dy < mapa.len() {
                        mapa[i + dy]
                    } else {
                        capa
                    },
                ]
            };
            // Preservar el borde inmediato incluso en tramas más finas que el paso.
            let mut vecinos = mirar(1);
            if paso > 1 && vecinos == [capa; 4] {
                vecinos = mirar(paso);
            }
            if vecinos == [capa; 4] {
                continue;
            }
            let color = if capa == seleccion {
                [255, 224, 32, 255]
            } else if vecinos.contains(&seleccion) || vecinos.iter().any(|&v| v > capa) {
                [8, 12, 24, 255]
            } else {
                [0, 238, 255, 255]
            };
            pixel.copy_from_slice(&color);
        }
    }
}

pub(super) struct Editor {
    guia:guia::Guia,
    doc: Arc<trabajo::Documento>,
    plano: Option<Plano>,
    medicion: Option<(String, MedicionBordes)>,
    ppp: String,
    rx: Option<mpsc::Receiver<Tarea>>,
    aviso: String,
    ocupado: &'static str,
    activa: usize,
    seleccion: usize,
    metodo: Metodo,
    solo: bool,
    limites: bool,
    paso_limites: usize,
    editar: bool,
    cerrar: bool,
    rehacer: bool,
    historial: Vec<Historial>,
    futuro: Vec<Historial>,
    peticion: Option<bool>,
    tex: Option<egui::TextureHandle>,
    pantalla: Vec<u8>,
    detalle: super::visor::Detalle,
    distintos: usize,
    zoom: u8,
    ancla: Option<[i32; 2]>,
    extraer: bool,
    tolerancia: u8,
    modo: u8,
    marca: i32,
    afinar_guias: bool,
    propuesta: Option<Propuesta>,
    otra: usize,
    alcance: usize,
    trazos: Vec<usize>,
    mostrar_cambio: bool,
    puntos: Vec<[i32; 3]>,
    ultimo: Option<[i32; 2]>,
}

impl Editor {
    fn base(doc: Arc<trabajo::Documento>) -> Self {
        let solapes = doc.capas_psd.is_none() && crate::capas::solapes::disponible()
            && doc.im.rgba.chunks_exact(4).all(|p| p[3] == 255);
        Self {
            doc,
            plano: None,
            guia:Default::default(),
            medicion: None,
            ppp: String::new(),
            rx: None,
            aviso: String::new(),
            ocupado: "",
            activa: 0,
            seleccion: if solapes { 32 } else { 8 },
            metodo: if solapes { Metodo::Solapes } else { Metodo::Objetos },
            solo: false,
            limites: false,
            paso_limites: 0,
            editar: false,
            cerrar: false,
            rehacer: false,
            historial: Vec::new(),
            futuro: Vec::new(),
            peticion: None,
            tex: None,
            pantalla: Vec::new(),
            detalle: Default::default(),
            distintos: 0,
            zoom: 0,
            ancla: None,
            extraer: false,
            tolerancia: 20,
            modo: 0,
            marca: 1,
            afinar_guias: false,
            propuesta: None,
            otra: 1,
            alcance: 80,
            trazos: Vec::new(),
            mostrar_cambio: true,
            puntos: Vec::new(),
            ultimo: None,
        }
    }
    pub(super) fn abrir(doc: Arc<trabajo::Documento>) -> Self {
        let mut e = Self::base(doc);
        if let Some(p) = &e.doc.capas_psd {
            e.seleccion = p.capas.len();
            e.plano = Some(p.clone());
        } else {
            e.generar();
        }
        e
    }
    fn tarea(&mut self, titulo: &'static str, f: impl FnOnce() -> Tarea + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.aviso.clear();
        self.ocupado = titulo;
        std::thread::spawn(move || {
            let r = recrear_nucleo::entrada::atrapar(f).unwrap_or_else(|_| {
                Err("No se completó la operación. El original sigue intacto.".into())
            });
            let _ = tx.send(r);
        });
    }
    fn generar(&mut self) {
        let doc = self.doc.clone();
        let n = if self.metodo == Metodo::Figura {
            2
        } else {
            self.seleccion
        };
        let metodo = self.metodo;
        self.medicion = None;
        self.rehacer = false;
        self.tarea(
            "Separando capas y verificando la recomposición…",
            move || Plano::nuevo_con_metodo(&doc, n, metodo).map(Resultado::Plano),
        );
    }
    fn recibir(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.rx else { return };
        let r = match rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(60));
                return;
            }
            Err(_) => Err("Se interrumpió el cálculo.".into()),
        };
        self.rx = None;
        match r {
            Ok(Resultado::Plano(p)) => {
                self.plano = Some(p);
                self.guia=Default::default();
                self.activa = 0;
                self.solo = false;
                self.editar = false;
                self.cerrar = false;
                self.historial.clear();
                self.futuro.clear();
                self.puntos.clear();
                self.trazos.clear();
                self.ultimo = None;
                self.propuesta = None;
                self.modo = 0;
                self.tex = None;
                self.ancla = None;
                self.extraer = false;
            }
            Ok(Resultado::Uniones(lista))=>{
                self.guia.limpiar_uniones(); self.guia.uniones=lista;
                if self.guia.uniones.is_empty(){self.aviso="No se encontraron uniones en desacuerdo entre capas compatibles.".into();}
                else{self.seleccionar_union(0);self.alcance=12;}
            }
            Ok(Resultado::Vista(v)) => {
                self.guia.evaluar(&v.plano,true);
                self.propuesta = Some(v);
                self.mostrar_cambio = true;
                self.tex = None;
            }
            Ok(Resultado::Archivo(s, psd)) => {
                self.aviso = s;
                if psd {
                    self.editar = false;
                    self.cerrar = false;
                }
            }
            Ok(Resultado::Medicion(nombre, resultado,mapa)) => {
                self.guia.nombre=nombre.clone();
                self.guia.referencia=Some(mapa.into());
                self.guia.inicial=resultado.interior;
                self.guia.actual=resultado.interior;
                self.guia.previa=None;
                self.medicion = Some((nombre, resultado));
            }
            Err(e) => self.aviso = e,
        }
    }
    fn medir_limites(&mut self) {
        let Some(plano) = self.plano.clone() else {
            return;
        };
        let Some(ruta) = rfd::FileDialog::new()
            .set_title("Elegir máscara de referencia a tamaño original")
            .add_filter("Máscara de etiquetas", &["png"])
            .pick_file()
        else {
            return;
        };
        self.medicion = None;
        self.tarea("Comparando límites sin tolerancia…", move || {
            let nombre = ruta
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let (m,mapa)=plano.medir_con_guia(&ruta)?;
            Ok(Resultado::Medicion(nombre,m,mapa))
        });
    }

    fn mostrar_medicion(&mut self, ui: &mut egui::Ui) {
        let Some((nombre, m)) = &self.medicion else {
            return;
        };
        ui.group(|ui| {
            ui.label(fuerte("Límites visibles · 0 px de tolerancia", 14.));
            ui.add(egui::Label::new(nombre.as_str()).truncate())
                .on_hover_text(nombre.as_str());
            if let (Some(f1), Some(cumple)) = (m.f1_pantalla(), m.cumple_98()) {
                ui.label(fuerte(&format!("F1 exacto global {f1}"), 16.));
                if cumple {
                    ui.colored_label(super::BIEN, "El conjunto alcanza el 98 %");
                } else {
                    ui.label("El conjunto queda por debajo del 98 %");
                }
                if let Some((aprobadas,total))=m.resumen_regiones(){
                    ui.label(format!("{aprobadas} de {total} regiones alcanzan el 98 %"))
                        .on_hover_text("Incluye el fondo. Se emparejan regiones por área común. Una región sin pareja cuenta como fallo.");
                }
                ui.weak(format!(
                    "{} aciertos · {} de más · {} omitidos",
                    miles(m.tp as usize),
                    miles(m.fp as usize),
                    miles(m.omitidos as usize)
                ));
                ui.weak("El umbral se compara sin redondear.");
                if let Some(px)=m.distancias(None) {
                    ui.separator();
                    ui.label("Distancia entre bordes");
                    ui.horizontal(|ui|{
                        ui.label("Escala");
                        ui.add(egui::TextEdit::singleline(&mut self.ppp).desired_width(88.).hint_text("Opcional").char_limit(18));
                        ui.label("ppp");
                    }).response.on_hover_text("Píxeles por pulgada del archivo a su escala actual. Usa la misma resolución en ambos ejes. Deja en blanco si se desconoce.");
                    let texto=self.ppp.trim();
                    let fisica=texto.replace(',', ".").parse::<f64>().ok().and_then(|v| m.distancias(Some(v)));
                    if !texto.is_empty() && fisica.is_none(){ui.weak("Usa una resolución positiva y finita.");}
                    egui::Grid::new("distancias_limites").show(ui,|ui|{
                        for (i,nombre) in ["Media","HD95","Máxima"].into_iter().enumerate(){
                            ui.label(nombre);
                            ui.monospace(format!("{:.3} px",px[i]));
                            if let Some(mm)=fisica{ui.monospace(format!("{:.4} mm",mm[i]));}
                            ui.end_row();
                        }
                    });
                    ui.weak("HD95 es el mayor percentil 95 de las dos direcciones.");
                }else{
                    ui.weak("Se necesitan bordes en ambos mapas para medir distancias.");
                }
            } else {
                ui.weak("Sin límites en ambos mapas. F1 no evaluable.");
            }
        });
    }
    fn guardar(&mut self, psd: bool) {
        let Some(p) = self.plano.as_ref() else { return };
        let base = std::path::Path::new(&self.doc.nombre)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy();
        let ext = if psd { "psd" } else { "png" };
        let nombre = if psd {
            format!("{base}-capas.psd")
        } else {
            format!("{base}-capa-{}.png", self.activa + 1)
        };
        let Some(mut ruta) = rfd::FileDialog::new()
            .add_filter(ext, &[ext])
            .set_file_name(nombre)
            .save_file()
        else {
            return;
        };
        if ruta.extension().is_none() {
            ruta.set_extension(ext);
        }
        if !ruta
            .extension()
            .is_some_and(|v| v.eq_ignore_ascii_case(ext))
        {
            self.aviso = format!("Usa la extensión .{ext}.");
            return;
        }
        let p = p.clone();
        let i = self.activa;
        self.tarea("Guardando una copia…", move || {
            let datos = if psd {
                p.exportar_psd()?
            } else {
                trabajo::png_rgba(p.w, p.h, &p.componer(Some(i)))?
            };
            nativa::guardar_copia(&ruta, &datos)?;
            Ok(Resultado::Archivo(
                format!("Guardado en {}", ruta.display()),
                psd,
            ))
        });
    }

    fn memorizar(&mut self, previo: Historial) {
        self.guia.limpiar_uniones();
        self.medicion = None;
        self.tex = None;
        self.puntos.clear();
        self.trazos.clear();
        self.ultimo = None;
        self.propuesta = None;
        self.editar = true;
        self.aviso.clear();
        self.futuro.clear();
        self.historial.push(previo);
        // Los movimientos comparten la memoria de las máscaras, los cortes no.
        let mut vistos = std::collections::HashSet::new();
        let mut bytes = 0usize;
        let mut cuantos = 0;
        for h in self.historial.iter().rev().take(30) {
            for c in &h.capas {
                if vistos.insert(c.identidad()) {
                    bytes += 4 * c.w * c.h
                }
            }
            if bytes > 320 * 1024 * 1024 && cuantos > 0 {
                break;
            }
            cuantos += 1;
        }
        self.historial.drain(..self.historial.len() - cuantos);
    }
    fn navegar(&mut self, rehacer: bool) {
        let (desde, hacia) = if rehacer {
            (&mut self.futuro, &mut self.historial)
        } else {
            (&mut self.historial, &mut self.futuro)
        };
        if let (Some(p), Some(h)) = (&mut self.plano, desde.pop()) {
            hacia.push(Historial {
                capas: std::mem::replace(&mut p.capas, h.capas),
                activa: self.activa,
            });
            self.medicion = None;
            self.puntos.clear();
            self.trazos.clear();
            self.ultimo = None;
            self.propuesta = None;
            self.guia.limpiar_uniones();
            self.activa = h.activa;
            self.tex = None;
            self.editar = true;
            self.aviso.clear();
            self.ancla = None;
        }
    }

    fn panel(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.);
        ui.label(fuerte("Separación", 16.));
        let optico = crate::capas::solapes::optico_disponible();
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.metodo, Metodo::Solapes, "Solapes");
            ui.selectable_value(&mut self.metodo, Metodo::Objetos, "Objetos");
            ui.selectable_value(&mut self.metodo, Metodo::Detalle, "Detalle");
            ui.selectable_value(&mut self.metodo, Metodo::Variacional, "Variacional");
            ui.selectable_value(&mut self.metodo, Metodo::Figura, "Figura");
            ui.selectable_value(&mut self.metodo, Metodo::Interiores, "Interiores");
            ui.selectable_value(&mut self.metodo, Metodo::Regiones, "Regiones");
            ui.selectable_value(&mut self.metodo, Metodo::Cruces, "Cruces");
            if optico {
                ui.selectable_value(&mut self.metodo, Metodo::Optico, "Óptico experimental");
            }
        });
        let recalcular = optico || self.metodo != Metodo::Optico;
        ui.weak(match self.metodo {
            Metodo::Optico if !optico => "Las capas de Óptico se conservan y puedes editarlas. Para recalcular elige otro método o recupera la carpeta optico.",
            Metodo::Optico => "Analiza límites a resolución original en imágenes opacas. Puede tardar varios minutos. Las regiones pueden compartir capa.",
            Metodo::Solapes => "Separa piezas por color, contacto y continuidad a resolución original. Las regiones pueden compartir capa. Con transparencia se usa Detalle.",
            Metodo::Interiores => "Con dos capas separa el objeto principal por textura y contraste. Con tres o más agrupa regiones por color y contacto. Experimental.",
            Metodo::Figura => "Separa figura y fondo en dos capas. Combina contraste y distribución del color en cuatro direcciones. Experimental.",
            Metodo::Variacional => "Refina los límites de Detalle por tramos. Combina color, orientación y continuidad. Requiere más memoria y tiempo.",
            Metodo::Detalle => "Sigue contornos de forma libre. Elige 2 capas para distinguir figura y fondo, o más para separar varias regiones. Puede tardar más.",
            Metodo::Objetos => "Busca siluetas o compara tres escalas en cuatro sentidos. Puede tardar más.",
            Metodo::Regiones => "Agrupa zonas vecinas por contraste. Cálculo rápido.",
            Metodo::Cruces => "Separa discos y bandas curvas que se cruzan. Agrupa el resto en el fondo. Si no detecta cruces, usa Objetos.",
        });
        let minimo = self.metodo.minimo();
        self.seleccion = self.seleccion.max(minimo);
        if self.metodo != Metodo::Figura {
            ui.add(
                egui::Slider::new(&mut self.seleccion, minimo..=MAX_CAPAS).text("Máximo de capas"),
            );
        }
        if ui.add_enabled(recalcular, egui::Button::new("Recalcular desde el original")).clicked() {
            if self.editar {
                self.rehacer = true;
            } else {
                self.generar();
                return;
            }
        }
        if self.rehacer {
            ui.label("Se descartarán los cambios de este panel.");
            if ui.add_enabled(recalcular, egui::Button::new("Descartar y recalcular")).clicked() {
                self.generar();
                return;
            }
            if ui.button("Cancelar").clicked() {
                self.rehacer = false
            }
        }
        if optico {
            boton_analisis_optico(ui, &mut self.aviso);
        }
        let Some(p) = &self.plano else { return };
        ui.weak(format!("{} · {} capas", p.metodo, p.capas.len()));
        if p.regiones > 0 && p.regiones != p.capas.len() {
            ui.weak(format!("{} regiones de partida", miles(p.regiones)));
        }
        if p.paso > 1 {
            ui.weak(format!("Guía reducida {}× · Píxeles a tamaño real", p.paso));
        }
        if ui.add_enabled(self.propuesta.is_none(),egui::Button::new("Medir límites con PNG…"))
            .on_hover_text(format!(
                "Elige una máscara opaca de {} × {} px con un color por región y fondo negro para el F1 interior. Se comparan las capas visibles del plano actual, incluso con la vista aislada. En los solapamientos cuenta la capa visible superior. No se guarda ningún archivo.",
                p.w, p.h
            ))
            .clicked()
        {
            self.medir_limites();
            return;
        }
        self.mostrar_medicion(ui);
        let Some(p) = &mut self.plano else { return };
        ui.separator();
        let previo = Historial {
            capas: p.capas.clone(),
            activa: self.activa,
        };
        let mut cambio = false;
        let n = p.capas.len();
        egui::ScrollArea::vertical()
            .id_salt("lista-capas")
            .max_height(230.)
            .show(ui, |ui| {
                for i in (0..n).rev() {
                    let c = &mut p.capas[i];
                    ui.push_id(i, |ui| {
                        ui.horizontal(|ui| {
                            cambio |= ui
                                .checkbox(&mut c.visible, "")
                                .on_hover_text("Visibilidad en el PSD")
                                .changed();
                            let [r, g, b] = c.tinta.unwrap_or(c.media);
                            ui.colored_label(Color32::from_rgb(r, g, b), "■");
                            let nombre = if c.nombre.trim().is_empty() {
                                "Sin nombre"
                            } else {
                                &c.nombre
                            };
                            if ui
                                .selectable_label(self.activa == i, nombre)
                                .on_hover_text(format!("{} píxeles", miles(c.area)))
                                .clicked()
                            {
                                if self.activa != i {
                                    self.puntos.clear();
                                    self.trazos.clear();
                                    self.ultimo = None;
                                    if self.propuesta.take().is_some() {
                                        self.tex = None;
                                    }
                                    self.activa = i;
                                    if self.solo || self.limites {
                                        self.tex = None;
                                    }
                                }
                            }
                        });
                    });
                }
            });
        ui.separator();
        let i = self.activa;
        let c = &mut p.capas[i];
        cambio |= ui
            .add(
                egui::TextEdit::singleline(&mut c.nombre)
                    .char_limit(100)
                    .desired_width(f32::INFINITY),
            )
            .changed();
        ui.horizontal(|ui| {
            ui.label("X");
            cambio |= ui
                .add(egui::DragValue::new(&mut c.posicion[0]).range(-(c.w as i32)..=p.w as i32))
                .changed();
            ui.label("Y");
            cambio |= ui
                .add(egui::DragValue::new(&mut c.posicion[1]).range(-(c.h as i32)..=p.h as i32))
                .changed();
        });
        cambio |= ui
            .add(egui::Slider::new(&mut c.opacidad, 0..=255).text("Opacidad"))
            .changed();
        ui.horizontal(|ui| {
            let mut color = c.tinta.unwrap_or(c.media);
            if ui.color_edit_button_srgb(&mut color).changed() {
                c.tinta = Some(color);
                cambio = true
            }
            ui.label("Tinta plana");
            if ui
                .add_enabled(c.tinta.is_some(), egui::Button::new("Restaurar color"))
                .clicked()
            {
                c.tinta = None;
                cambio = true;
            }
        });
        ui.horizontal(|ui| {
            if ui
                .add_enabled(i + 1 < n, egui::Button::new("Subir"))
                .clicked()
            {
                p.capas.swap(i, i + 1);
                self.activa += 1;
                cambio = true;
            }
            if ui.add_enabled(i > 0, egui::Button::new("Bajar")).clicked() {
                p.capas.swap(i, i - 1);
                self.activa -= 1;
                cambio = true;
            }
            if ui
                .add_enabled(n > 1, egui::Button::new("Eliminar"))
                .clicked()
            {
                p.capas.remove(i);
                self.activa = i.min(n - 2);
                cambio = true;
            }
        });
        ui.separator();
        let anterior = self.modo;
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.modo, 0, "Mover");
            ui.selectable_value(&mut self.modo, 1, "Color");
            ui.selectable_value(&mut self.modo, 2, "Guías");
            ui.selectable_value(&mut self.modo, 3, "Polígono");
            if n >= 2 {
                ui.selectable_value(&mut self.modo, 4, "Corregir límites");
            }
        });
        if self.modo == 4 && n < 2 {
            self.modo = 0;
        }
        if anterior != self.modo {
            self.puntos.clear();
            self.trazos.clear();
            self.ultimo = None;
            if self.propuesta.take().is_some() {
                self.tex = None;
            }
            self.ancla = None;
        }
        self.extraer = self.modo == 1;
        let mut calcular = std::mem::take(&mut self.guia.solicitar_vista);
        let mut aceptar = std::mem::take(&mut self.guia.aceptar);
        let mut invalidar = false;
        match self.modo {
            0 => {
                ui.weak("Selecciona una capa en el lienzo y arrástrala para moverla.");
            }
            1 => {
                ui.add(egui::Slider::new(&mut self.tolerancia, 0..=255).text("Tolerancia"));
                ui.weak("Pulsa en una zona conectada de color similar para separarla.");
            }
            _ => {
                let corregir = self.modo == 4;
                if corregir {
                    if self.otra == i || self.otra >= n {
                        self.otra = usize::from(i == 0);
                    }
                    ui.label("Intercambiar píxeles con");
                    let otra_inicial = self.otra;
                    egui::ComboBox::from_id_salt("otra-capa")
                        .selected_text(format!("{} · {}", self.otra + 1, p.capas[self.otra].nombre))
                        .show_ui(ui, |ui| {
                            for (j, c) in p.capas.iter().enumerate().rev() {
                                if j != i {
                                    ui.selectable_value(
                                        &mut self.otra,
                                        j,
                                        format!("{} · {}", j + 1, c.nombre),
                                    );
                                }
                            }
                        });
                    if self.otra != otra_inicial {
                        self.puntos.clear();
                        self.trazos.clear();
                        self.ultimo = None;
                        invalidar = true;
                    }
                    invalidar |= ui
                        .add(egui::Slider::new(&mut self.alcance, 0..=768).text("Alcance (px)"))
                        .changed();
                    ui.weak("Verde lleva píxeles a la capa activa y naranja a la otra. Los cambios de color frenan el trazo. Alcance cero mueve solo los píxeles marcados.");
                }
                if self.modo != 3 {
                    ui.horizontal_wrapped(|ui| {
                        ui.selectable_value(
                            &mut self.marca,
                            1,
                            if corregir { "A la activa" } else { "Interior" },
                        );
                        ui.selectable_value(
                            &mut self.marca,
                            2,
                            if corregir { "A la otra" } else { "Exterior" },
                        );
                    });
                    if !corregir {
                        ui.weak("Marca el objeto en verde y el exterior en naranja sobre la capa seleccionada.");
                    }
                    invalidar|=ui.checkbox(&mut self.afinar_guias,"Afinar con Variacional")
                        .on_hover_text("Las marcas quedan fijas mientras se ajustan los límites. Puede tardar más.").changed();
                } else {
                    ui.weak("Haz clic para colocar vértices. El último se une al primero.");
                }
                ui.horizontal_wrapped(|ui| {
                    let hay = !self.puntos.is_empty();
                    if ui
                        .add_enabled(
                            hay,
                            egui::Button::new(if self.modo == 3 {
                                "Quitar vértice"
                            } else {
                                "Quitar trazo"
                            }),
                        )
                        .clicked()
                    {
                        if self.modo == 3 {
                            self.puntos.pop();
                        } else {
                            self.puntos.truncate(self.trazos.pop().unwrap_or(0));
                        }
                        self.ultimo = None;
                        invalidar = true;
                    }
                    if ui.add_enabled(hay, egui::Button::new("Limpiar")).clicked() {
                        self.puntos.clear();
                        self.trazos.clear();
                        self.ultimo = None;
                        invalidar = true;
                    }
                });
                if invalidar {
                    self.propuesta = None;
                    self.tex = None;
                    self.aviso.clear();
                }
                let listo = match self.modo {
                    2 => {
                        self.puntos.iter().any(|p| p[2] == 1)
                            && self.puntos.iter().any(|p| p[2] == 2)
                    }
                    3 => self.puntos.len() >= 3,
                    _ => !self.puntos.is_empty(),
                };
                if let Some(v) = &self.propuesta {
                    let [a, b] = v.cuenta;
                    ui.label(if corregir {
                        format!("A la activa +{} px · A la otra +{} px", miles(a), miles(b))
                    } else {
                        format!("Nueva capa · {} píxeles", miles(a))
                    });
                    if corregir && self.alcance > 0 {
                        ui.weak("Revisa los contornos en la vista ampliada. Si el cambio cruza el borde, reduce el alcance o marca el lado opuesto.");
                    }
                    if ui
                        .checkbox(&mut self.mostrar_cambio, "Mostrar propuesta")
                        .changed()
                    {
                        self.tex = None;
                    }
                    ui.horizontal_wrapped(|ui| {
                        aceptar |= ui
                            .add_enabled(self.guia.permite_aplicar(),egui::Button::new(if corregir {
                                "Aplicar corrección"
                            } else {
                                "Separar capa"
                            }))
                            .clicked();
                        if ui.button("Descartar propuesta").clicked() {
                            self.propuesta = None;
                            self.tex = None;
                        }
                    });
                } else {
                    calcular |= ui
                        .add_enabled(listo, egui::Button::new("Vista previa"))
                        .clicked();
                    if !corregir {
                        ui.weak("Para trazar sobre toda la imagen, recalcula con una sola capa.");
                    }
                }
            }
        }
        if cambio {
            self.memorizar(previo);
            return;
        }
        if aceptar && self.guia.permite_aplicar() && let Some(v) = self.propuesta.take() {
            let indice = v.seleccion;
            if self.modo==4{
                self.guia.correcciones=self.guia.correcciones.saturating_add(1);
                self.guia.area=v.area_calculada;
            }
            if let Some(anterior) = self.plano.replace(v.plano) {
                self.memorizar(Historial {
                    capas: anterior.capas,
                    activa: i,
                });
            }
            self.activa = indice;
            if self.modo != 4 {
                self.modo = 0;
            }
            self.aviso = if self.modo==4{"Corrección aplicada. La composición se conserva. Busca uniones otra vez para actualizar las sugerencias."}else{"Cambio aplicado. La composición conserva todos los píxeles."}.into();
        } else if calcular && let Some(p) = self.plano.clone() {
            let pts = self.puntos.clone();
            let modo = self.modo;
            let otra = self.otra;
            let radio = self.alcance;
            let afinar = self.afinar_guias;
            self.tarea("Calculando y verificando la propuesta…", move || {
                let v = if modo == 4 {
                    p.proponer_revision(i, otra, &pts, radio, afinar)?
                } else {
                    p.proponer_corte(i, &pts, modo == 3, modo == 2 && afinar)?
                };
                Ok(Resultado::Vista(v))
            });
        }
    }

    fn lienzo(&mut self, ui: &mut egui::Ui) {
        let Some(p) = &self.plano else { return };
        ui.horizontal_wrapped(|ui| {
            if ui
                .checkbox(&mut self.solo, "Aislar seleccionada")
                .on_hover_text("Solo cambia la vista. El PSD conserva todas las capas.")
                .changed()
            {
                self.tex = None;
            }
            ui.checkbox(&mut self.limites, "Ver límites")
                .on_hover_text("Resalta los bordes de las capas visibles. Los trazos no se guardan en el PSD ni en el PNG.");
            for (v, t) in [(0, "Ajustar"), (1, "1×"), (2, "2×"), (4, "4×")] {
                ui.selectable_value(&mut self.zoom, v, t);
            }
        });
        if self.propuesta.is_some() {
            ui.weak(if self.mostrar_cambio {
                "Vista previa · Aplica los cambios o sigue dibujando."
            } else {
                "Vista anterior · La propuesta sigue pendiente."
            });
        }
        let tam = egui::vec2(p.w as f32, p.h as f32);
        let ppp = ui.ctx().pixels_per_point();
        // Al reducir la vista, un trazo de un solo píxel de origen puede desaparecer.
        let paso = if self.limites {
            ui.weak("Capa seleccionada en amarillo · Otros límites en cian · Solo en pantalla");
            let ajuste = if self.zoom == 0 {
                (tam.x / ui.available_width().max(1.)).max(tam.y / ui.available_height().max(1.))
            } else {
                1.
            };
            ((ajuste / ppp).round() as usize).max(1)
        } else {
            0
        };
        if self.paso_limites != paso {
            self.paso_limites = paso;
            self.tex = None;
        }
        if self.tex.is_none() {
            let solo = self.solo.then_some(self.activa);
            let mut px = p.componer(solo);
            self.distintos = p.distintos(&px);
            if self.limites {
                pintar_limites(&mut px, &p.propietarios(solo), p.w, self.activa, paso);
            }
            if self.mostrar_cambio
                && let Some(v) = &self.propuesta
            {
                for (q, &k) in px.chunks_exact_mut(4).zip(&v.cambios) {
                    let tinta: [u16; 3] = match k {
                        1 => [18, 221, 155],
                        2 => [255, 112, 36],
                        _ => continue,
                    };
                    for c in 0..3 {
                        q[c] = ((u16::from(q[c]) + tinta[c]) / 2) as u8;
                    }
                    q[3] = 255;
                }
            }
            self.tex = Some(textura(ui.ctx(), "capas", p.w, p.h, &px));
            self.pantalla = px;
            self.detalle = Default::default();
        }
        if self.solo {
            ui.weak("Vista aislada · El PSD usa las casillas de visibilidad.");
        } else if self.distintos == 0 {
            ui.colored_label(super::BIEN, format!("Recomposición exacta a {} × {} px · 0 píxeles distintos",miles(p.w),miles(p.h)))
                .on_hover_text("Mide los píxeles del lienzo. Activa Ver límites para comprobar si cada recorte corresponde a un objeto.");
        } else {
            ui.label(format!(
                "{} píxeles distintos de la página abierta",
                miles(self.distintos)
            ));
        }
        let k = if self.zoom == 0 {
            (ui.available_width() / tam.x)
                .min(ui.available_height() / tam.y)
                .max(0.001)
        } else {
            self.zoom as f32 / ppp
        };
        let tex = self.tex.as_ref().unwrap().clone();
        let mut previo = None;
        let p = self.plano.as_mut().unwrap();
        let mut area=egui::ScrollArea::both();
        let union=self.guia.uniones.get(self.guia.indice)
            .filter(|u| self.modo==4 && u.activa==self.activa && u.otra==self.otra)
            .map(|u|egui::vec2(u.x as f32+0.5,u.y as f32+0.5)*k);
        if self.guia.centrar && let Some(centro)=union{
            self.guia.centrar=false;
            area=area.scroll_offset((centro-ui.available_size()*0.5).max(egui::Vec2::ZERO));
        }
        area.show(ui, |ui| {
            let (rect, r) = ui.allocate_exact_size(tam * k, Sense::click_and_drag());
            let rect = super::visor::alinear(rect, ppp);
            let pintor = ui.painter_at(rect);
            let fondo = ui.visuals().faint_bg_color;
            pintor.rect_filled(rect, 0, ui.visuals().extreme_bg_color);
            let clip = rect.intersect(ui.clip_rect());
            let celda = 14.;
            let inicio = (clip.min - rect.min) / celda;
            let fin = (clip.max - rect.min) / celda;
            for y in inicio.y as i32..=fin.y as i32 {
                for x in inicio.x as i32..=fin.x as i32 {
                    if (x + y) % 2 == 0 {
                        pintor.rect_filled(
                            egui::Rect::from_min_size(
                                rect.min + egui::vec2(x as f32, y as f32) * celda,
                                Vec2::splat(celda),
                            ),
                            0,
                            fondo,
                        );
                    }
                }
            }
            self.detalle.pintar(
                &pintor,
                rect,
                ui.clip_rect(),
                &tex,
                [p.w, p.h],
                &self.pantalla,
                false,
            );
            if let Some(centro)=union && self.puntos.is_empty() && self.propuesta.is_none(){
                let xy=rect.min+centro;
                pintor.circle_stroke(xy,21.,egui::Stroke::new(4.,Color32::from_black_alpha(170)));
                pintor.circle_stroke(xy,21.,egui::Stroke::new(2.,Color32::from_rgb(255,194,66)));
            }
            if !ui.is_enabled() {
                return;
            }
            if self.modo >= 2 {
                let previos = self.puntos.len();
                let poligono = self.modo == 3;
                let pos = |v: [i32; 3]| rect.min + egui::vec2(v[0] as f32, v[1] as f32) * k;
                let r = r.on_hover_cursor(egui::CursorIcon::Crosshair);
                if poligono {
                    if r.clicked()
                        && let Some(xy) = r.interact_pointer_pos()
                    {
                        let xy = (xy - rect.min) / k;
                        if self.puntos.len() < 2048 {
                            self.puntos.push([
                                xy.x.round().clamp(0., tam.x) as i32,
                                xy.y.round().clamp(0., tam.y) as i32,
                                0,
                            ]);
                        }
                    }
                    for (i, &pt) in self.puntos.iter().enumerate() {
                        let a = pos(pt);
                        if i > 0 || self.puntos.len() > 2 {
                            let b =
                                pos(self.puntos[(i + self.puntos.len() - 1) % self.puntos.len()]);
                            pintor.line_segment([a, b], egui::Stroke::new(3., Color32::BLACK));
                            pintor
                                .line_segment([a, b], egui::Stroke::new(1.5, Color32::LIGHT_GREEN));
                        }
                        pintor.circle_filled(a, 3.5, Color32::WHITE);
                        pintor.circle_stroke(a, 3.5, egui::Stroke::new(1., Color32::BLACK));
                    }
                } else {
                    if (r.clicked() || r.dragged() || r.drag_started())
                        && let Some(xy) = r.interact_pointer_pos()
                    {
                        let xy = (xy - rect.min) / k;
                        let x = xy.x.floor().clamp(0., tam.x - 1.) as i32;
                        let y = xy.y.floor().clamp(0., tam.y - 1.) as i32;
                        let [a, b] = self.ultimo.unwrap_or([x, y]);
                        let n = (x - a).abs().max((y - b).abs()).max(1);
                        for t in 1..=n {
                            let (px, py) = (a + (x - a) * t / n, b + (y - b) * t / n);
                            if self.puntos.len() < 100_000
                                && (p.capas[self.activa].contiene(px, py)
                                    || self.modo == 4
                                        && p.capas
                                            .get(self.otra)
                                            .is_some_and(|c| c.contiene(px, py)))
                                && self.puntos.last() != Some(&[px, py, self.marca])
                            {
                                if self.ultimo.is_none() && self.puntos.len() == previos
                                    || self.trazos.is_empty()
                                {
                                    self.trazos.push(self.puntos.len());
                                }
                                self.puntos.push([px, py, self.marca]);
                            }
                        }
                        // Entrar en la zona visible inicia el trazo aunque se haya
                        // presionado el ratón fuera de las dos capas.
                        if self.ultimo.is_some() || self.puntos.len() != previos {
                            self.ultimo = Some([x, y]);
                        }
                    }
                    if !ui.input(|i| i.pointer.primary_down()) {
                        self.ultimo = None;
                    }
                    for &pt in &self.puntos {
                        let color = if pt[2] == 1 {
                            Color32::from_rgb(21, 208, 125)
                        } else {
                            Color32::from_rgb(255, 106, 36)
                        };
                        pintor.circle_filled(
                            pos(pt) + Vec2::splat(k * 0.5),
                            (k * 0.62).max(2.),
                            color,
                        );
                    }
                }
                if self.puntos.len() != previos {
                    self.aviso.clear();
                    if self.propuesta.take().is_some() {
                        self.tex = None;
                    }
                    ui.ctx().request_repaint();
                }
                return;
            }
            if (r.clicked() || r.drag_started())
                && let Some(punto) = ui
                    .input(|i| i.pointer.press_origin())
                    .or_else(|| r.interact_pointer_pos())
            {
                let xy = (punto - rect.min) / k;
                let (x, y) = (xy.x.floor() as i32, xy.y.floor() as i32);
                let objetivo = if self.solo {
                    Some(self.activa)
                } else {
                    p.capas.iter().rposition(|c| c.contiene(x, y))
                };
                if let Some(i) = objetivo {
                    if self.activa != i {
                        self.activa = i;
                        if self.limites {
                            self.tex = None;
                        }
                        ui.ctx().request_repaint();
                    }
                    if self.extraer && r.clicked() {
                        let h = Historial {
                            capas: p.capas.clone(),
                            activa: i,
                        };
                        match p.extraer(i, x, y, self.tolerancia) {
                            Ok(()) => {
                                previo = Some(h);
                                self.activa = i + 1;
                                self.extraer = false;
                            }
                            Err(e) => self.aviso = e,
                        }
                    } else if r.drag_started() && !self.extraer {
                        self.ancla = Some(p.capas[i].posicion);
                        previo = Some(Historial {
                            capas: p.capas.clone(),
                            activa: i,
                        });
                    }
                }
            }
            if let Some([a, b]) = self.ancla
                && let Some(origen) = ui.input(|i| i.pointer.press_origin())
                && let Some(pos) = r.interact_pointer_pos()
            {
                let d = (pos - origen) / k;
                let c = &mut p.capas[self.activa];
                let posicion = [
                    (a + d.x.round() as i32).clamp(-(c.w as i32), p.w as i32),
                    (b + d.y.round() as i32).clamp(-(c.h as i32), p.h as i32),
                ];
                if c.posicion != posicion {
                    c.posicion = posicion;
                    self.medicion = None;
                    self.tex = None;
                    ui.ctx().request_repaint();
                }
            }
            if r.drag_stopped() || !ui.input(|i| i.pointer.primary_down()) {
                self.ancla = None
            }
        });
        if let Some(h) = previo {
            self.memorizar(h);
            ui.ctx().request_repaint();
        }
    }

    pub(super) fn plano_actual(&self)->Option<&Plano>{if self.rx.is_none(){self.plano.as_ref()}else{None}}
    pub(super) fn ui(&mut self, ui: &mut egui::Ui) -> bool {
        self.recibir(ui.ctx());
        let libre = self.rx.is_none();
        let mut salir = false;
        egui::Panel::top("acciones-capas").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(fuerte("Capas", 18.));
                if ui.add_enabled(libre, egui::Button::new("Volver")).clicked() {
                    if self.editar {
                        self.cerrar = true
                    } else {
                        salir = true;
                    }
                }
                if ui
                    .add_enabled(
                        libre && !self.historial.is_empty(),
                        egui::Button::new("Deshacer"),
                    )
                    .clicked()
                {
                    self.navegar(false);
                }
                if ui.add_enabled(libre && !self.futuro.is_empty(), egui::Button::new("Rehacer")).clicked() {
                    self.navegar(true);
                }
                if ui.add_enabled(libre && self.plano.is_some(), egui::Button::new("Guardar proyecto")).clicked() {
                    self.peticion = Some(true);
                }
                if ui.add_enabled(libre, egui::Button::new("Abrir proyecto")).clicked() {
                    self.peticion = Some(false);
                }
                if ui
                    .add_enabled(
                        libre && self.plano.is_some() && self.propuesta.is_none(),
                        egui::Button::new(egui::RichText::new("Guardar PSD").color(Color32::WHITE))
                            .fill(ACENTO),
                    )
                    .clicked()
                {
                    self.guardar(true);
                }
                if ui
                    .add_enabled(
                        libre && self.plano.is_some() && self.propuesta.is_none(),
                        egui::Button::new("Capa en PNG"),
                    )
                    .clicked()
                {
                    self.guardar(false);
                }
                if self.rx.is_some() {
                    ui.spinner();
                    ui.label(self.ocupado);
                }
            });
            self.controles_guia(ui);
            if self.cerrar {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Hay cambios sin guardar.");
                    if ui.button("Descartar y volver").clicked() {
                        salir = true;
                    }
                    if ui.button("Seguir editando").clicked() {
                        self.cerrar = false;
                    }
                });
            }
            if !self.aviso.is_empty() {
                ui.label(&self.aviso);
            }
        });
        egui::Panel::right("inspector-capas")
            .resizable(true)
            .default_size(312.)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.add_enabled_ui(self.rx.is_none(), |ui| self.panel(ui));
                });
            });
        egui::CentralPanel::default().show(ui, |ui| {
            ui.add_enabled_ui(self.rx.is_none(), |ui| self.lienzo(ui));
        });
        salir
    }
}
