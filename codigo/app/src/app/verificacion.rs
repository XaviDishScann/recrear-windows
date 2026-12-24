//! Verificación de lo que se guardó, sin usar la previsualización reducida.
use super::{App, Formato, egui, miles};
use crate::zonas::{Cuenta, Informe, medir};
use std::path::Path;

pub struct RevisionArchivo {
    pub nombre: String,
    pub tamano: [usize; 2],
    pub lienzo: Informe,
    pub archivo: Informe,
    pub exportacion: Informe,
    pub estandar: Option<Informe>,
    pub protegidas: usize,
    pub permitidas: usize,
}

fn raster(svg: &[u8], w: usize, h: usize, nativo: bool) -> Result<Vec<u8>, String> {
    let t = crate::tipografia_svg::leer(svg, nativo)?;
    if t.size().width() != w as f32 || t.size().height() != h as f32 {
        return Err(format!(
            "El SVG mide {} × {} y el lienzo {} × {}. No se ha reescalado.",
            t.size().width(),
            t.size().height(),
            w,
            h
        ));
    }
    let mut pm = resvg::tiny_skia::Pixmap::new(w as u32, h as u32)
        .ok_or("No hay memoria para verificar el SVG.")?;
    pm.fill(resvg::tiny_skia::Color::WHITE);
    resvg::render(
        &t,
        resvg::tiny_skia::Transform::identity(),
        &mut pm.as_mut(),
    );
    Ok(pm.take())
}

impl App {
    pub fn revision_archivo(&self) -> Option<&RevisionArchivo> {
        self.revision.as_ref()?.as_ref().ok()
    }
    pub fn verificar_archivo(&self, f: Formato, p: &Path) -> Result<RevisionArchivo, String> {
        let doc = self.doc.as_ref().ok_or("Falta el documento original.")?;
        let (w, h) = (doc.im.w, doc.im.h);
        let original = &doc.im.rgba;
        let aprobado = self
            .pintado_actual()
            .ok_or("Falta el lienzo para comparar.")?;
        let (a, b) = self.vista_estudio.zonas_exportacion(self.estudio.as_ref());
        let datos = std::fs::read(p).map_err(|e| e.to_string())?;
        let comparar = |x: &[u8], y: &[u8]| medir(x, y, w, h, &a, &b);
        let (archivo, exportacion, estandar) = {
            let rgba = match f {
                Formato::Zip => return Err("El ZIP contiene el proyecto base.".into()),
                Formato::Png => {
                    let im = image::load_from_memory_with_format(&datos, image::ImageFormat::Png)
                        .map_err(|e| e.to_string())?;
                    if im.width() as usize != w || im.height() as usize != h {
                        return Err(format!(
                            "El PNG mide {} × {} y el lienzo {} × {}.",
                            im.width(),
                            im.height(),
                            w,
                            h
                        ));
                    }
                    im.into_rgba8().into_raw()
                }
                _ => raster(&datos, w, h, true)?,
            };
            let ar = comparar(original, &rgba)?;
            let ex = comparar(aprobado, &rgba)?;
            drop(rgba);
            // Segunda lectura sin composición de contornos de Recrear. Reutiliza
            // las fuentes incrustadas y aplica las reglas SVG de resvg directamente.
            let adicional = if f != Formato::Png
                && std::str::from_utf8(&datos).is_ok_and(|s| s.contains("data-recrear-trazo="))
            {
                Some(comparar(aprobado, &raster(&datos, w, h, false)?)?)
            } else {
                None
            };
            (ar, ex, adicional)
        };
        Ok(RevisionArchivo {
            nombre: p
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            tamano: [w, h],
            lienzo: comparar(original, aprobado)?,
            archivo,
            exportacion,
            estandar,
            protegidas: b.len(),
            permitidas: a.len(),
        })
    }
    pub(super) fn comprobar_salida(&mut self, f: Formato, p: &Path) {
        self.revision = None;
        self.mostrar_revision = false;
        if f == Formato::Zip
            || (self.estudio.is_none() && self.pintado_texto.is_none() && f != Formato::SvgTexto)
        {
            return;
        }
        let r = recrear_nucleo::entrada::atrapar(|| self.verificar_archivo(f, p))
            .map_err(|_| String::from("No se pudo completar la lectura de comprobación."))
            .and_then(|r| r);
        if let Ok(r) = &r {
            let alertas = r.archivo.fuera.n + r.archivo.protegido.n;
            self.aviso = format!(
                "Guardado · {} px distintos al exportar · {} px fuera de zona o protegidos",
                miles(r.exportacion.total.n),
                miles(alertas)
            );
        } else {
            self.aviso = String::from("Archivo guardado. No se pudo verificar.");
        }
        self.revision = Some(r);
        self.mostrar_revision = true;
    }
    pub(super) fn panel_revision(&mut self, ctx: &egui::Context) {
        if !self.mostrar_revision {
            return;
        }
        let Some(estado) = &self.revision else {
            return;
        };
        let mut abierto = true;
        let mut listo = false;
        egui::Window::new("Revisión de la exportación")
            .open(&mut abierto).collapsible(false)
            .default_width(565.).resizable(true).vscroll(true)
            .show(ctx, |ui|{
                let r=match estado{Ok(r)=>r,Err(e)=>{
                    ui.colored_label(ui.visuals().error_fg_color,"Archivo guardado sin verificar");
                    ui.label(e);return;
                }};
                ui.horizontal(|ui|{
                    listo=ui.button("Cerrar").clicked();
                    ui.add(egui::Label::new(egui::RichText::new(&r.nombre).strong()).truncate()).on_hover_text(&r.nombre);
                });
                ui.weak(format!("{} × {} px   ·   {} áreas previstas   ·   {} protegidas",r.tamano[0],r.tamano[1],r.permitidas,r.protegidas));
                ui.add_space(4.);
                let fuera=r.archivo.fuera.n;
                let protegido=r.archivo.protegido.n;
                if protegido+fuera>0{
                    ui.colored_label(ui.visuals().warn_fg_color,format!("Revisar {} px protegidos y {} px fuera de zona.",miles(protegido),miles(fuera)));
                }else{
                    ui.label("Todos los cambios están en zonas previstas.");
                }
                ui.separator();
                ui.strong("Píxeles distintos frente al original");
                tabla(ui,"zonas_archivo",&[("Edición",&r.lienzo),("Archivo guardado",&r.archivo)]);
                ui.separator();
                ui.strong("Diferencias introducidas al exportar");
                let mut filas=vec![("Recrear",&r.exportacion)];
                if let Some(i)=&r.estandar {filas.push(("SVG estándar",i));}
                tabla(ui,"cotejo_exportacion",&filas);
                ui.weak("Se compara cada canal RGB a tamaño nativo. Pasa el puntero por una cifra para ver intensidad y ubicación.");
                if r.estandar.is_some(){ui.weak("La segunda lectura usa resvg con las fuentes del archivo y los trazos SVG estándar. Otros visores pueden variar.");}
                ui.separator();
                ui.label("El archivo ya está guardado.");
            });
        self.mostrar_revision = abierto && !listo;
    }
}

fn tabla(ui: &mut egui::Ui, id: &str, filas: &[(&str, &Informe)]) {
    egui::ScrollArea::horizontal().id_salt(id).auto_shrink([false,true]).show(ui,|ui|{
        egui::Grid::new(id).spacing([14.,8.]).striped(true).show(ui,|ui|{
            for titulo in ["Comparación","Total","Previstos","Fuera","Protegidos","Δ máx."]{ui.weak(titulo);}
            ui.end_row();
            for &(nombre,r) in filas {
                ui.label(nombre);
                let cuenta=|ui:&mut egui::Ui,c:&Cuenta,marcar:bool|{
                    let color=if marcar && c.n>0 {ui.visuals().warn_fg_color}else{ui.visuals().text_color()};
                    let texto=c.primero.map(|[x,y]|format!("Primer cambio en ({x}, {y})\nMáximo {} de 255 · Media {:.2}",c.maximo,c.media())).unwrap_or_else(||"Sin diferencias".into());
                    ui.colored_label(color,miles(c.n)).on_hover_text(texto);
                };
                cuenta(ui,&r.total,false);
                cuenta(ui,&r.previsto,false);
                cuenta(ui,&r.fuera,true);
                cuenta(ui,&r.protegido,true);
                ui.label(r.total.maximo.to_string());
                ui.end_row();
            }
        });
    });
}
