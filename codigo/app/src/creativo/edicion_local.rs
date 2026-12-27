//! Editor de texto en una copia del raster fuente, sin pasar por Recrear.
mod estricto_codec;
mod fondo;
mod parche;

use super::{Capa, Contenido, Escena, texto::Texto};
use egui::{ColorImage, Pos2, Rect, TextureHandle, TextureOptions, Vec2};
use estricto_codec::FuenteRaster;
use parche::Zona;
use std::{
    io::Write,
    path::{Path, PathBuf},
};

const TOPE_ARCHIVO: u64 = 128 * 1024 * 1024;
const TOPE_PARCHE: usize = 4_000_000;

pub(crate) struct Editor {
    fuente: FuenteRaster,
    nombre: String,
    vista: TextureHandle,
    vista_parche: Option<(TextureHandle, Zona)>,
    origen: Option<Pos2>,
    zona: Option<Zona>,
    viejo: Option<Zona>,
    marcando_viejo: bool,
    texto: Option<Texto>,
    nota: String,
}

impl Editor {
    pub(crate) fn abrir(ctx: &egui::Context, ruta: &Path) -> Result<Self, String> {
        use std::io::Read;
        let mut datos = Vec::new();
        std::fs::File::open(ruta)
            .map_err(|e| e.to_string())?
            .take(TOPE_ARCHIVO + 1)
            .read_to_end(&mut datos)
            .map_err(|e| e.to_string())?;
        if datos.len() as u64 > TOPE_ARCHIVO {
            return Err("La fuente supera 128 MiB.".into());
        }
        let fuente = FuenteRaster::abrir(&datos)?;
        super::escena::revisar(fuente.ancho as usize, fuente.alto as usize)?;
        let nombre = ruta
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let vista = ctx.load_texture(
            "fuente-local",
            miniatura(
                &fuente.muestras,
                fuente.ancho as usize,
                fuente.alto as usize,
                fuente.profundidad,
            ),
            TextureOptions::LINEAR,
        );
        Ok(Self {
            fuente,
            nombre,
            vista,
            vista_parche: None,
            origen: None,
            zona: None,
            viejo: None,
            marcando_viejo: false,
            texto: None,
            nota: String::new(),
        })
    }

    fn seleccionar(&mut self, z: Zona) {
        self.zona = None;
        self.viejo = None;
        self.texto = None;
        self.vista_parche = None;
        self.nota = String::new();
        if z.ancho() < 4 || z.alto() < 4 || z.ancho().saturating_mul(z.alto()) > TOPE_PARCHE {
            self.nota = "Selecciona entre 4 × 4 px y 4 megapíxeles.".into();
            return;
        }
        match parche::fondo(&self.fuente, z).and_then(|modelo| {
            let fondo = modelo.color((z.x0 + z.x1) / 2, (z.y0 + z.y1) / 2);
            let medio =
                (u32::from(fondo[0]) * 21 + u32::from(fondo[1]) * 72 + u32::from(fondo[2]) * 7)
                    / 100;
            let umbral = if self.fuente.profundidad == 16 {
                32768
            } else {
                128
            };
            let tinta = if medio < umbral { 255 } else { 0 };
            Texto::local(z.ancho(), z.alto(), [tinta; 3])
        }) {
            Ok(t) => {
                self.zona = Some(z);
                self.texto = Some(t);
            }
            Err(e) => self.nota = e,
        }
    }

    fn marcar_viejo(&mut self, viejo: Zona) {
        self.vista_parche = None;
        if self.zona.is_some_and(|z| z.contiene_zona(viejo)) {
            self.viejo = Some(viejo);
            self.nota.clear();
        } else {
            self.viejo = None;
            self.nota = "El segundo recuadro debe quedar dentro del área inicial.".into();
        }
    }

    fn preparar(&self) -> Result<(Zona, Vec<u16>, usize, &'static str), String> {
        let z = self.zona.ok_or("Selecciona el área del texto.")?;
        let viejo = self.viejo.ok_or("Marca el texto original con Mayús + arrastrar.")?;
        let t = self
            .texto
            .as_ref()
            .ok_or("Falta la configuración de texto.")?;
        if !t.puede_exportar_sin_recorte() {
            return Err("El texto se sale de la selección o la fuente no contiene todos los caracteres. Ajusta el tamaño o elige otra fuente.".into());
        }
        let (w, h) = (z.ancho(), z.alto());
        let mut escena = Escena::nueva(w, h);
        escena.transparente = true;
        escena.capas.push(Capa::nueva(
            "Texto editado",
            Contenido::Texto(t.clone()),
            w as f32,
            h as f32,
            w,
            h,
        ));
        let capa = escena.render(1.)?;
        // Cobertura en el perímetro implica que no podemos garantizar
        // que la tinta nueva haya quedado íntegramente dentro del recuadro.
        if capa.rgba.chunks_exact(4).enumerate().any(|(i, p)| {
            let (x, y) = (i % w, i / w);
            p[3] != 0 && (x == 0 || x + 1 == w || y == 0 || y + 1 == h)
        }) {
            return Err("La tinta nueva toca el borde. Reduce el tamaño del texto o vuelve a seleccionar con más margen.".into());
        }
        let base = parche::fondo(&self.fuente, z)?;
        let muestras = parche::componer(&self.fuente, z, viejo, &capa.rgba, base)?;
        let cambios = parche::verificar(
            &self.fuente.muestras,
            &muestras,
            self.fuente.ancho as usize,
            self.fuente.alto as usize,
            z,
        )?;
        Ok((z, muestras, cambios, base.nombre()))
    }

    fn exportar(&self, ruta: &Path) -> Result<usize, String> {
        if !ruta
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("png"))
        {
            return Err("Esta garantía solo está disponible en una copia .png.".into());
        }
        let (_, muestras, cuenta, _) = self.preparar()?;
        if cuenta == 0 {
            return Err("La edición no cambió ningún píxel.".into());
        }
        let bytes = self.fuente.codificar(&muestras)?;
        guardar_verificado(ruta, &bytes, |releido| {
            self.fuente.verificar(releido, &muestras)
        })?;
        Ok(cuenta)
    }

    fn imagen(&mut self, ui: &mut egui::Ui) {
        let lienzo = Vec2::new(self.fuente.ancho as f32, self.fuente.alto as f32);
        let escala = (ui.available_width().max(1.) / lienzo.x)
            .min(370.0 / lienzo.y)
            .min(2.);
        let (r, res) = ui.allocate_exact_size(lienzo * escala, egui::Sense::drag());
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.));
        let p = ui.painter().with_clip_rect(r);
        p.image(self.vista.id(), r, uv, egui::Color32::WHITE);
        let punto = |pos: Pos2| {
            Pos2::new(
                ((pos.x - r.left()) / escala).clamp(0., lienzo.x),
                ((pos.y - r.top()) / escala).clamp(0., lienzo.y),
            )
        };
        let caja = |z: Zona| {
            Rect::from_min_max(
                r.min + Vec2::new(z.x0 as f32, z.y0 as f32) * escala,
                r.min + Vec2::new(z.x1 as f32, z.y1 as f32) * escala,
            )
        };
        if let Some((t, z)) = &self.vista_parche {
            p.image(t.id(), caja(*z), uv, egui::Color32::WHITE);
        }
        let borde = |rect: Rect, color| {
            p.rect_stroke(
                rect,
                0.,
                egui::Stroke::new(2., color),
                egui::StrokeKind::Inside,
            )
        };
        let principal = egui::Color32::from_rgb(94, 72, 220);
        let antigua = egui::Color32::from_rgb(196, 94, 36);
        if let Some(z) = self.zona {
            borde(caja(z), principal);
        }
        if let Some(z) = self.viejo {
            borde(caja(z), antigua);
        }
        if res.drag_started() {
            self.marcando_viejo = ui.input(|i| i.modifiers.shift);
            self.origen = ui
                .input(|i| i.pointer.press_origin())
                .or(res.interact_pointer_pos());
        }
        if let (Some(a), Some(b)) = (self.origen, res.interact_pointer_pos()) {
            let (a, b) = (punto(a), punto(b));
            let z = Zona {
                x0: a.x.min(b.x).floor() as usize,
                y0: a.y.min(b.y).floor() as usize,
                x1: a.x.max(b.x).ceil() as usize,
                y1: a.y.max(b.y).ceil() as usize,
            };
            borde(caja(z), if self.marcando_viejo { antigua } else { principal });
            if res.drag_stopped() {
                if self.marcando_viejo {
                    self.marcar_viejo(z);
                } else {
                    self.seleccionar(z);
                }
            }
        }
        if !ui.input(|i| i.pointer.primary_down()) {
            self.origen = None;
        }
    }

    /// Devuelve true cuando se debe cerrar el editor.
    pub(crate) fn interfaz(&mut self, ctx: &egui::Context) -> bool {
        let mut cerrar = false;
        let modal=egui::Modal::new(egui::Id::unique("recrear-edicion-local")).show(ctx,|ui|{
            let ancho=(ctx.content_rect().width()-42.).clamp(300.,950.);
            ui.set_width(ancho);
            ui.heading("Editar texto sin redibujar");
            ui.small("Arrastra el área de edición. Dentro de ella, usa Mayús + arrastrar para marcar solo el texto viejo, incluidos sus bordes suaves. Todo lo que quede en ese segundo recuadro se sustituirá.");
            ui.small("La vista previa es orientativa. Revisa el cambio antes de guardar la copia verificada.");
            egui::ScrollArea::vertical().max_height((ctx.content_rect().height()-130.).max(160.)).show(ui,|ui|{
                self.imagen(ui);
                if let Some(t)=&mut self.texto {
                    let anterior=t.clone();
                    ui.collapsing("Texto y tipografía",|ui|t.controles(ui));
                    if self.texto.as_ref()!=Some(&anterior){
                        self.vista_parche=None;
                        self.nota.clear();
                    }
                    ui.horizontal(|ui|{
                        if ui.button("Revisar cambio").clicked() {
                            match self.preparar() {
                                Ok((z,muestras,n,metodo))=>{
                                    let w=self.fuente.ancho as usize;
                                    let parche:Vec<u16>=(z.y0..z.y1).flat_map(|y|muestras[(y*w+z.x0)*4..(y*w+z.x1)*4].iter().copied()).collect();
                                    self.vista_parche=Some((ctx.load_texture("parche-local",miniatura(&parche,z.ancho(),z.alto(),self.fuente.profundidad),TextureOptions::LINEAR),z));
                                    self.nota=format!("{n} píxeles cambian dentro; 0 fuera. Fondo {metodo} estimado. Se protege lo que queda fuera del recuadro naranja y de la tinta nueva.");
                                }
                                Err(e)=>{self.vista_parche=None;self.nota=e;}
                            }
                        }
                        if ui.add_enabled(self.vista_parche.is_some(), egui::Button::new("Exportar PNG verificado…")).clicked()
                            && let Some(mut ruta)=rfd::FileDialog::new().add_filter("PNG",&["png"]).set_file_name(format!("{}-editado.png",self.nombre)).save_file()
                        {
                            if ruta.extension().is_none(){ruta.set_extension("png");}
                            self.nota=match self.exportar(&ruta){
                                Ok(n)=>format!("Copia verificada: {n} píxeles dentro, 0 fuera. {}",ruta.display()),
                                Err(e)=>e,
                            };
                        }
                    });
                }
                if !self.nota.is_empty() {ui.label(&self.nota);}
            });
            cerrar=ui.button("Cerrar").clicked();
        });
        cerrar || modal.should_close()
    }
}

fn miniatura(datos: &[u16], w: usize, h: usize, prof: u8) -> ColorImage {
    let f = (1400.0 / (w.max(h) as f32)).min(1.);
    let (a, b) = (
        (w as f32 * f).round().max(1.) as usize,
        (h as f32 * f).round().max(1.) as usize,
    );
    let mut rgba = Vec::with_capacity(a * b * 4);
    for y in 0..b {
        for x in 0..a {
            let k = ((y * h / b) * w + x * w / a) * 4;
            rgba.extend(datos[k..k + 4].iter().map(|&v| {
                if prof == 16 {
                    ((u32::from(v) + 128) / 257) as u8
                } else {
                    v as u8
                }
            }));
        }
    }
    ColorImage::from_rgba_unmultiplied([a, b], &rgba)
}

fn guardar_verificado(
    ruta: &Path,
    bytes: &[u8],
    verificar: impl FnOnce(&[u8]) -> Result<(), String>,
) -> Result<(), String> {
    let sello = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| e.to_string())?
        .as_nanos();
    let carpeta = ruta
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let tmp: PathBuf = carpeta.join(format!(
        ".recrear-verificado-{}-{sello}.tmp",
        std::process::id()
    ));
    let mut f = std::fs::File::create_new(&tmp).map_err(|e| e.to_string())?;
    let r = (|| {
        f.write_all(bytes)
            .and_then(|_| f.sync_all())
            .map_err(|e| e.to_string())?;
        drop(f);
        let releido = std::fs::read(&tmp).map_err(|e| e.to_string())?;
        verificar(&releido)?;
        // Publicar la misma entidad verificada, sin sobrescribir ni una ruta
        // preexistente ni la fuente. No usar rename que pueda sobrescribir.
        std::fs::hard_link(&tmp,ruta).map_err(|e|format!("No se publicó la copia. Elige un nombre nuevo en un disco local que admita enlaces físicos: {e}"))
    })();
    let _ = std::fs::remove_file(tmp);
    r
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn temporal() -> PathBuf {
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let d = std::env::temp_dir().join(format!("recrear-local-{}-{t}", std::process::id()));
        std::fs::create_dir(&d).unwrap();
        d
    }

    #[test]
    fn verifica_en_disco_antes_de_publicar_y_no_sobrescribe() {
        let d = temporal();
        let p = d.join("copia.png");
        assert!(
            guardar_verificado(&p, b"erroneo", |_| Err("Datos no verificados".into())).is_err()
        );
        assert!(!p.exists());
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 0);
        guardar_verificado(&p, b"aprobado", |x| {
            assert_eq!(x, b"aprobado");
            Ok(())
        })
        .unwrap();
        assert!(guardar_verificado(&p, b"otro", |_| Ok(())).is_err());
        assert_eq!(std::fs::read(&p).unwrap(), b"aprobado");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn flujo_del_editor_conserva_rgba16_al_reabrir() {
        let d = temporal();
        let fuente = d.join("fuente.png");
        let copia = d.join("copia.png");
        let (w, h) = (160usize, 100usize);
        let z = Zona {
            x0: 22,
            y0: 20,
            x1: 138,
            y1: 72,
        };
        let mut inicial = [60001u16, 61431, 65535, 65535].repeat(w * h);
        for y in 28..46 {
            for x in 35..70 {
                inicial[(y * w + x) * 4..(y * w + x) * 4 + 3].fill(100);
            }
        }
        inicial[..4].copy_from_slice(&[33333, 8888, 5678, 0]);
        let mut datos = Vec::new();
        let mut enc = png::Encoder::new(&mut datos, w as u32, h as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Sixteen);
        let mut escritor = enc.write_header().unwrap();
        escritor
            .write_image_data(
                &inicial
                    .iter()
                    .flat_map(|v| v.to_be_bytes())
                    .collect::<Vec<_>>(),
            )
            .unwrap();
        escritor.finish().unwrap();
        std::fs::write(&fuente, &datos).unwrap();
        let ctx = egui::Context::default();
        let mut editor = Editor::abrir(&ctx, &fuente).unwrap();
        editor.seleccionar(z);
        assert!(editor.preparar().is_err());
        editor.marcar_viejo(Zona { x0: 35, y0: 28, x1: 70, y1: 46 });
        editor
            .texto
            .as_mut()
            .unwrap()
            .poner_local("Muestra")
            .unwrap();
        let total = editor.exportar(&copia).unwrap();
        let guardado = FuenteRaster::abrir(&std::fs::read(&copia).unwrap()).unwrap();
        assert_eq!(guardado.profundidad, 16);
        assert_eq!(guardado.muestras[..4], inicial[..4]);
        assert_eq!(
            parche::verificar(&inicial, &guardado.muestras, w, h, z).unwrap(),
            total
        );
        assert!(total > 0);
        assert_eq!(std::fs::read(&fuente).unwrap(), datos);
        std::fs::remove_dir_all(d).unwrap();
    }
}
