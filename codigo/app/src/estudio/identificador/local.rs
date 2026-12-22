use super::{Caja, Estudio, Ref, egui, trabajo};
use recrear_texto::{
    contraste::{self, Ajuste},
    fuentes::Catalogo,
    lienzo::Img,
};
use std::sync::mpsc::{self, Receiver, TryRecvError};

#[derive(Default)]
pub(super) struct Local {
    pub texto: String,
    primera: Option<(Caja, Vec<Ajuste>, bool)>,
    carpeta: Option<Receiver<Vec<std::sync::Arc<recrear_texto::fuentes::Familia>>>>,
    aplicar_medida: bool,
    actual: Option<Vec<Ajuste>>,
    sugerencia: String,
    pendiente: Option<Receiver<Result<(Vec<Ajuste>, String), String>>>,
    aviso: String,
}

impl Local {
    pub fn limpiar(&mut self) {
        self.actual = None;
        self.aplicar_medida = false;
        self.pendiente = None;
        self.texto.clear();
        self.aviso.clear();
        self.sugerencia.clear();
    }
    fn buscar(&mut self, ui: &egui::Ui, est: &Estudio, png: &[u8]) {
        let png = png.to_vec();
        let texto = self.texto.clone();
        let cat = est.cat.clone();
        let ctx = ui.ctx().clone();
        let (tx, rx) = mpsc::channel();
        self.aplicar_medida = false;
        self.pendiente = Some(rx);
        self.actual = None;
        self.aviso.clear();
        self.sugerencia.clear();
        std::thread::spawn(move || {
            let analizar = || -> Result<(Vec<Ajuste>, String), String> {
                let p = image::load_from_memory_with_format(&png, image::ImageFormat::Png)
                    .map_err(|_| "Recorte PNG ilegible.")?
                    .into_rgba8();
                let img = Img {
                    w: p.width() as usize,
                    h: p.height() as usize,
                    rgba: p.into_raw(),
                };
                let ajustar = |cat: &Catalogo| -> Result<(Vec<Ajuste>, String), String> {
                    let lista = contraste::analizar(cat, &img, &texto)?;
                    let cerca = lista[0].error + 0.01;
                    let caras: Vec<_> = lista
                        .iter()
                        .take_while(|r| r.error <= cerca)
                        .filter_map(|r| cat.familia(&r.familia)?.cara_estilo(r.peso, r.cursiva))
                        .collect();
                    let sugerencia = if caras.len() > 1 {
                        recrear_texto::fuentes::desempate::sugerir(&caras, 4).texto
                    } else {
                        String::new()
                    };
                    Ok((lista, sugerencia))
                };
                if let Some(c) = cat {
                    ajustar(c.cat())
                } else {
                    let fuentes = Catalogo::cargar(&trabajo::carpetas_texto().0).con_sistema();
                    ajustar(&fuentes)
                }
            };
            let _ = tx.send(analizar());
            ctx.request_repaint();
        });
    }
    /// Devuelve true si hace falta recortar una segunda línea.
    pub fn mostrar(
        &mut self,
        ui: &mut egui::Ui,
        est: &mut Estudio,
        caja: Caja,
        png: &[u8],
        puede_cambiar: bool,
    ) -> bool {
        let mut otra = false;
        if let Some(rx) = &self.carpeta {
            match rx.try_recv() {
                Ok(nuevas) => {
                    let mut familias = est
                        .cat
                        .as_ref()
                        .map(|c| c.cat().familias.clone())
                        .unwrap_or_default();
                    let previas = familias.len();
                    let mut nombres: std::collections::HashSet<_> =
                        familias.iter().map(|f| f.nombre.to_lowercase()).collect();
                    familias.extend(
                        nuevas
                            .into_iter()
                            .filter(|f| nombres.insert(f.nombre.to_lowercase())),
                    );
                    let n = familias.len() - previas;
                    if n > 0 {
                        est.cat = Some(std::sync::Arc::new(Catalogo { familias }));
                        self.actual = None;
                        self.primera = None;
                        self.sugerencia.clear();
                    }
                    self.aviso = if n > 0 {
                        format!("{n} familias nuevas en este documento. Repite la medición.")
                    } else {
                        "No hay familias nuevas compatibles en esta carpeta.".into()
                    };
                    self.carpeta = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.carpeta = None;
                    self.aviso = "Lectura de fuentes interrumpida.".into();
                }
                Err(TryRecvError::Empty) => {
                    ui.ctx()
                        .request_repaint_after(std::time::Duration::from_millis(150));
                }
            }
        }
        if let Some(rx) = &self.pendiente {
            let r = match rx.try_recv() {
                Ok(r) => Some(r),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => {
                    Some(Err("La comparación local se interrumpió.".into()))
                }
            };
            if let Some(r) = r {
                self.pendiente = None;
                match r {
                    Ok((filas, pista)) => {
                        self.actual = Some(filas);
                        self.sugerencia = pista;
                    }
                    Err(e) => self.aviso = e,
                }
            }
        }
        let segunda = self.primera.is_some();
        egui::CollapsingHeader::new(if segunda{"Contrastar con la primera muestra"}else{"Comparar con fuentes locales"})
            .id_salt("contraste_local").default_open(segunda).show(ui,|ui|{
            ui.horizontal_wrapped(|ui| {
                if let Some(ct) = &est.cat {let n=ct.cat().familias.len(); ui.weak(if n==1 {"1 familia local".into()} else {format!("{n} familias locales")});}
                if ui.add_enabled(self.carpeta.is_none() && self.pendiente.is_none() && est.cat.is_some(),egui::Button::new("Añadir carpeta…"))
                    .on_hover_text("Compara fuentes TTF, TTC y OTF propias, sin instalarlas. Se añaden las familias nuevas solo al documento. El SVG las nombra sin adjuntar sus archivos.").clicked() {
                    if let Some(dir) = rfd::FileDialog::new().set_title("Carpeta de fuentes").pick_folder() {
                        let (tx,rx)=mpsc::channel();
                        self.carpeta=Some(rx);
                        let ctx=ui.ctx().clone();
                        std::thread::spawn(move || {
                            let _ = tx.send(Catalogo::de_carpeta_privada(dir));
                            ctx.request_repaint();
                        });
                    }
                }
                if self.carpeta.is_some(){ui.spinner();}
            });
            ui.weak("Transcribe la línea tal como se ve, incluidos signos y espacios. Se procesa en este equipo.");
            let r=ui.add_enabled(self.pendiente.is_none(),egui::TextEdit::singleline(&mut self.texto)
                .hint_text("Texto exacto del recorte").desired_width(f32::INFINITY))
                .accessible_name("Texto exacto del recorte");
            if r.changed(){self.actual=None; self.aviso.clear();}
            ui.horizontal_wrapped(|ui|{
                let repetida=self.primera.as_ref().is_some_and(|p|p.0==caja);
                if ui.add_enabled(!repetida && self.carpeta.is_none() && self.pendiente.is_none()&&!self.texto.trim().is_empty(),egui::Button::new("Medir ajuste local")).clicked(){
                    self.buscar(ui,est,png);
                }
                if self.pendiente.is_some(){ui.spinner();}
                if repetida{ui.label("Selecciona otra línea.");}
                if segunda && ui.add_enabled(self.pendiente.is_none(),egui::Button::new("Quitar primera muestra")).clicked(){
                    self.primera=None;
                    self.aplicar_medida=false;
                }
            });
            if !self.aviso.is_empty(){ui.label(&self.aviso);}
            let Some(filas)=&self.actual else{return};
            let mut muestras=vec![];
            if let Some((_,f,_))=&self.primera{muestras.push(f.clone());}
            muestras.push(filas.clone());
            let comparadas=contraste::combinar(&muestras);
            let finales=if comparadas.len()==1{"1 finalista".into()}else{format!("{} finalistas",comparadas.len())};
            ui.strong(format!("{finales} · {}", if muestras.len()==1{"1 muestra"}else{"2 muestras"}));
            if comparadas.is_empty(){ui.label("No hay una cara finalista común. Revisa si las dos líneas usan el mismo estilo.");return}
            if muestras.len()>1 {
                if contraste::compatible(&muestras,&comparadas[0]) {
                    ui.strong("Dibujo compatible en ambas líneas. Identidad sin confirmar.");
                }else{
                    ui.colored_label(ui.visuals().warn_fg_color,"Identidad indeterminada. Las líneas no respaldan una misma candidata con suficiente precisión.");
                }
            }
            if comparadas.get(1).is_some_and(|b|(b.error-comparadas[0].error).abs()<0.00001){
                ui.colored_label(ui.visuals().warn_fg_color,"Empate de dibujo. Comprueba la fuente declarada o añade letras diferentes.");
            }
            if !self.sugerencia.is_empty() && self.primera.is_none(){
                ui.horizontal_wrapped(|ui|{
                    ui.label(format!("Busca otra línea que incluya «{}» para distinguir las caras más cercanas.",self.sugerencia));
                    if ui.small_button("Copiar caracteres").clicked(){ui.ctx().copy_text(self.sugerencia.clone());}
                });
            }
            ui.weak("Error relativo de tinta. Cero indica el mismo dibujo en el área medida.");
            if comparadas[0].error > 0.05 {
                ui.colored_label(ui.visuals().warn_fg_color, "La fuente original podría faltar. Comprueba otra línea o añade su carpeta.")
                    .on_hover_text("Aviso orientativo con error mayor de 0,05. Un error menor tampoco confirma la identidad.");
            }
            let con_espacios=self.primera.as_ref().map_or_else(||self.texto.trim().contains(' '),|p| p.2);
            if comparadas.iter().take(5).any(|a| a.medida.is_some()) && matches!(est.sel.as_slice(),[Ref::C(_)]) {
                ui.checkbox(&mut self.aplicar_medida, "Aplicar también tamaño y espaciado")
                    .on_hover_text("Usa el cuerpo, interletraje y separación de palabras estimados de la primera muestra, en píxeles originales. Se restablece la escala horizontal de la caja.");
            }
            for (i,a) in comparadas.iter().take(5).enumerate() {
                ui.push_id(i,|ui|{
                ui.horizontal_wrapped(|ui|{
                    ui.label(format!("{} {}{}",a.familia,a.peso,if a.cursiva{" cursiva"}else{""}));
                    ui.monospace(format!("{:.5}",a.error).replace('.',","));
                    if matches!(est.sel.as_slice(),[Ref::C(_)]) && est.cat.is_some() && ui.small_button("Aplicar").on_hover_text("Aplicar familia, peso y cursiva al texto seleccionado. Se puede deshacer.").clicked(){
                        let m = a.medida.filter(|_| self.aplicar_medida);
                        est.estilo(&recrear_estudio::Estilo{font:Some(a.familia.clone()),wt:Some(a.peso),it:Some(a.cursiva),
                            size:m.map(|v|v.cuerpo), tracking:m.map(|v|v.tracking), esc:m.map(|_|1.0),ws:m.filter(|_|con_espacios).map(|v|v.espacios)});
                        ui.close_kind(egui::UiKind::Modal);
                    }
                });
                if let Some(m)=a.medida {
                    let s=if con_espacios {format!(" · palabras {:+.3} px",m.espacios)} else {String::new()};
                    ui.weak(format!("Cuerpo {:.3} px · letras {:+.3} px{s}",m.cuerpo,m.espaciado).replace('.',","));
                } else {ui.weak("Sin medida de espaciado fiable.");}
                });
            }
            if self.primera.is_none()&& ui.add_enabled(puede_cambiar,egui::Button::new("Contrastar con otra línea del mismo estilo")).clicked(){
                self.primera=Some((caja,filas.clone(),con_espacios));otra=true;
            }
        });
        otra
    }
}
