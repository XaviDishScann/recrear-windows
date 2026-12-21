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
    primera: Option<(Caja, Vec<Ajuste>)>,
    actual: Option<Vec<Ajuste>>,
    sugerencia: String,
    pendiente: Option<Receiver<Result<(Vec<Ajuste>, String), String>>>,
    aviso: String,
}

impl Local {
    pub fn limpiar(&mut self) {
        self.actual = None;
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
            ui.weak("Transcribe la línea tal como se ve, incluidos signos y espacios. Se procesa en este equipo.");
            let r=ui.add_enabled(self.pendiente.is_none(),egui::TextEdit::singleline(&mut self.texto)
                .hint_text("Texto exacto del recorte").desired_width(f32::INFINITY))
                .accessible_name("Texto exacto del recorte");
            if r.changed(){self.actual=None; self.aviso.clear();}
            ui.horizontal_wrapped(|ui|{
                let repetida=self.primera.as_ref().is_some_and(|p|p.0==caja);
                if ui.add_enabled(!repetida && self.pendiente.is_none()&&!self.texto.trim().is_empty(),egui::Button::new("Medir ajuste local")).clicked(){
                    self.buscar(ui,est,png);
                }
                if self.pendiente.is_some(){ui.spinner();}
                if repetida{ui.label("Selecciona otra línea.");}
                if segunda && ui.button("Quitar primera muestra").clicked(){self.primera=None;}
            });
            if !self.aviso.is_empty(){ui.label(&self.aviso);}
            let Some(filas)=&self.actual else{return};
            let mut muestras=vec![];
            if let Some((_,f))=&self.primera{muestras.push(f.clone());}
            muestras.push(filas.clone());
            let comparadas=contraste::combinar(&muestras);
            let finales=if comparadas.len()==1{"1 finalista".into()}else{format!("{} finalistas",comparadas.len())};
            ui.strong(format!("{finales} · {}", if muestras.len()==1{"1 muestra"}else{"2 muestras"}));
            if comparadas.is_empty(){ui.label("No hay una cara finalista común. Revisa si las dos líneas usan el mismo estilo.");return}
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
            for a in comparadas.iter().take(5) {
                ui.horizontal_wrapped(|ui|{
                    ui.label(format!("{} {}{}",a.familia,a.peso,if a.cursiva{" cursiva"}else{""}));
                    ui.monospace(format!("{:.5}",a.error));
                    if matches!(est.sel.as_slice(),[Ref::C(_)]) && est.cat.is_some() && ui.small_button("Aplicar").on_hover_text("Aplicar familia, peso y cursiva al texto seleccionado. Se puede deshacer.").clicked(){
                        est.estilo(&recrear_estudio::Estilo{font:Some(a.familia.clone()),wt:Some(a.peso),it:Some(a.cursiva),..Default::default()});
                        ui.close_kind(egui::UiKind::Modal);
                    }
                });
            }
            if self.primera.is_none()&& ui.add_enabled(puede_cambiar,egui::Button::new("Contrastar con otra línea del mismo estilo")).clicked(){
                self.primera=Some((caja,filas.clone()));otra=true;
            }
        });
        otra
    }
}
