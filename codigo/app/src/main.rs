//! Recrear para Windows: app de escritorio nativa. Sin navegador ni WebView: egui dibuja la interfaz con la GPU (wgpu)
//! y el núcleo en Rust recrea con Skia, igual que la app web.
//!
//! `Recrear.exe IMAGEN` abre la imagen al arrancar.
//! `Recrear.exe --autoprueba IMAGEN CARPETA [--comprobar]` es la prueba real del programa instalado: abre la ventana de
//! verdad, carga la imagen, pulsa «Recrear», exporta SVG, PNG y .zip (con --comprobar, además «Comprobar este equipo»),
//! hace una captura de la ventana, escribe `informe.json` y se cierra.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use eframe::egui;
use recrear_app::app::{App, Formato};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(PartialEq)]
enum Paso { Abriendo, Recreando, Comprobando, Captura, Esperando, Fin }

struct Autoprueba {
    app: App,
    salida: PathBuf,
    paso: Paso,
    t0: std::time::Instant,
    captura: Arc<Mutex<Option<Arc<egui::ColorImage>>>>,
    gpu: String,
    cuadros: u32,
    /// --comprobar: además, «Comprobar este equipo» (la ventana del informe sale en la captura)
    comprobar: bool,
    rgb: bool,
}

fn png(ruta: &std::path::Path, w: usize, h: usize, rgba: &[u8]) -> std::io::Result<()> {
    let f = std::io::BufWriter::new(std::fs::File::create(ruta)?);
    let mut e = png::Encoder::new(f, w as u32, h as u32);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().map_err(std::io::Error::other)?.write_image_data(rgba).map_err(std::io::Error::other)
}

/// Texto entre comillas para JSON.
fn json(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

impl Autoprueba {
    fn terminar(&mut self, ctx: &egui::Context, error: Option<String>) {
        let mut campos = vec![format!("\"segundos\":{:.2}", self.t0.elapsed().as_secs_f64()), format!("\"gpu\":{}", json(&self.gpu)), format!("\"cuadros\":{}", self.cuadros)];
        if let Some(d) = self.app.documento() { campos.push(format!("\"imagen\":{},\"w\":{},\"h\":{}", json(&d.nombre), d.im.w, d.im.h)); }
        if let Some(r) = self.app.recreacion() {
            campos.push(format!("\"motor\":{},\"quedan\":{},\"quedan_svg\":{},\"ms\":{},\"corregidos\":{}", json(&format!("{:?}", r.motor)), r.quedan, r.quedan_svg, r.ms, r.corregidos));
        }
        campos.push(format!("\"distintos\":{}", self.app.distintos()));
        campos.push(format!("\"comparador\":{}", json(&recrear_nucleo::comparar::instalado().unwrap_or_else(|| "CPU".into()))));
        campos.push(format!("\"aviso\":{}", json(self.app.aviso())));
        let mut ok = error.is_none() && self.app.recreacion().map(|r| r.quedan == 0 && r.quedan_svg == 0).unwrap_or(false) && self.app.distintos() == 0;
        if self.comprobar {
            let inf = self.app.informe_equipo();
            let cok = inf.map(|i| i.ok()).unwrap_or(false);
            campos.push(format!("\"comprobacion_ok\":{cok},\"comprobacion\":{}", json(&inf.map(|i| i.texto()).unwrap_or_else(|| "sin informe".into()))));
            ok = ok && cok;
        }
        campos.push(format!("\"ok\":{ok}"));
        if let Some(e) = error { campos.push(format!("\"error\":{}", json(&e))); }
        let _ = std::fs::write(self.salida.join("informe.json"), format!("{{{}}}\n", campos.join(",")));
        self.paso = Paso::Fin;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
}

impl eframe::App for Autoprueba {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.cuadros += 1;
        if self.gpu.is_empty() {
            self.gpu = frame.wgpu_render_state().map(|r| { let i = r.adapter.get_info(); format!("{} ({:?}, {:?})", i.name, i.backend, i.device_type) }).unwrap_or_else(|| "sin wgpu".into());
        }
        if self.rgb && let Some(p)=self.app.inicial.take(){self.app.abrir_rgb(&ctx,p);}
        self.app.ui(ui, frame);
        if self.paso == Paso::Fin { return; }
        if self.t0.elapsed().as_secs() > 3000 { return self.terminar(&ctx, Some("tiempo agotado".into())); }
        match self.paso {
            Paso::Abriendo if self.cuadros > 2 && !self.app.ocupado() => {
                if self.app.documento().is_none() { return self.terminar(&ctx, Some(format!("no se abrió la imagen: {}", self.app.aviso()))); }
                self.app.recrear(&ctx);
                self.paso = Paso::Recreando;
            }
            Paso::Recreando if !self.app.ocupado() && self.app.recreacion().is_some() => {
                let base = self.app.documento().map(|d| std::path::Path::new(&d.nombre).file_stem().unwrap_or_default().to_string_lossy().into_owned()).unwrap_or_default();
                let con_escena = self.app.recreacion().map(|r| r.escena.is_some()).unwrap_or(false);
                let mut fallos = Vec::new();
                for (f, ext) in [(Formato::Svg, "svg"), (Formato::Png, "png"), (Formato::Zip, "zip")] {
                    if f == Formato::Zip && !con_escena { continue; }
                    if let Err(e) = self.app.exportar_en(f, &self.salida.join(format!("{base}-recreacion.{ext}"))) { fallos.push(e); }
                }
                if !fallos.is_empty() { return self.terminar(&ctx, Some(fallos.join("; "))); }
                if self.comprobar { self.app.comprobar_equipo(&ctx); self.paso = Paso::Comprobando; } else { self.paso = Paso::Captura; }
            }
            Paso::Comprobando if !self.app.ocupado() => {
                if self.app.informe_equipo().is_none() { return self.terminar(&ctx, Some(format!("la comprobación no terminó: {}", self.app.aviso()))); }
                self.paso = Paso::Captura;
            }
            // un cuadro más para que la ventana enseñe el resultado antes de la captura
            Paso::Captura => {
                let c = self.captura.clone();
                ctx.request_screenshot(move |im| { *c.lock().unwrap() = Some(im); });
                self.paso = Paso::Esperando;
            }
            Paso::Esperando => {
                let tomada = self.captura.lock().unwrap().take();
                if let Some(im) = tomada {
                    let rgba: Vec<u8> = im.pixels().iter().flat_map(|p| p.to_array()).collect();
                    let _ = png(&self.salida.join("ventana.png"), im.resolution()[0], im.resolution()[1], &rgba);
                    return self.terminar(&ctx, None);
                }
            }
            _ => {}
        }
        ctx.request_repaint();
    }
}

/// La GPU (fase 5) se busca y se comprueba contra la CPU en segundo plano: hasta que pasa la autoprueba (y si no pasa),
/// todo va en la CPU, con el mismo resultado bit a bit. Con RECREAR_SIN_GPU=1 no se busca.
fn arrancar_gpu() {
    std::thread::spawn(|| { let _ = recrear_nucleo::entrada::atrapar(recrear_gpu::enchufe::instalar); });
}

fn main() -> eframe::Result {
    recrear_nucleo::cpu::relanzar_si_conviene();
    recrear_nucleo::equipo::iniciar();
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    let opciones = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_title("Recrear").with_inner_size([1280.0, 820.0]).with_drag_and_drop(true), ..Default::default() };
    if args.get(1).map(|a| a == "--autoprueba").unwrap_or(false) && args.len() >= 4 {
        let salida = PathBuf::from(&args[3]);
        let comprobar = args.iter().any(|a| a == "--comprobar");
        let rgb = args.iter().any(|a| a == "--rgb");
        let _ = std::fs::create_dir_all(&salida);
        // lo que pase antes de la ventana también queda escrito: el arranque y, si algo se rompe, el porqué
        let _ = std::fs::write(salida.join("arranque.txt"), format!("arrancó {:?}\n", args));
        let s3 = salida.clone();
        std::panic::set_hook(Box::new(move |i| { let _ = std::fs::write(s3.join("informe.json"), format!("{{\"ok\":false,\"error\":{}}}\n", json(&format!("pánico: {i}")))); }));
        arrancar_gpu();
        let mut app = App::default();
        app.inicial = Some(PathBuf::from(&args[2]));
        if args.iter().any(|v|v=="--paleta") {
            app.motor=recrear_app::trabajo::Motor::Paleta;
            app.modo=recrear_app::trabajo::Modo::Formas;
        } else if args.iter().any(|v|v=="--contornos") {
            app.motor=recrear_app::trabajo::Motor::Contornos;
            app.modo=recrear_app::trabajo::Modo::Formas;
        }
        let s2 = salida.clone();
        let r = eframe::run_native("Recrear", opciones, Box::new(move |_cc| Ok(Box::new(Autoprueba {
            app, salida, paso: Paso::Abriendo, t0: std::time::Instant::now(), captura: Arc::new(Mutex::new(None)), gpu: String::new(), cuadros: 0, comprobar, rgb }))));
        if let Err(e) = &r { let _ = std::fs::write(s2.join("informe.json"), format!("{{\"ok\":false,\"error\":{}}}\n", json(&e.to_string()))); }
        return r;
    }
    // un pánico que llegue hasta aquí cierra la app: queda anotado (fecha, mensaje y sitio) para poder diagnosticarlo
    let previo = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |i| { recrear_app::trabajo::anotar_fallo(&format!("pánico: {i}")); previo(i); }));
    arrancar_gpu();
    eframe::run_native("Recrear", opciones, Box::new(move |_cc| {
        let mut app = App::default();
        if let Some(p) = args.get(1) { app.inicial = Some(p.into()); }
        Ok(Box::new(app))
    }))
}
