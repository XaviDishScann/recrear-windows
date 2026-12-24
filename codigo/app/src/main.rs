//! Recrear para Windows: app de escritorio nativa. Sin navegador ni WebView: egui dibuja la interfaz con la GPU (wgpu)
//! y el núcleo en Rust recrea con Skia, igual que la app web.
//!
//! `Recrear.exe IMAGEN` abre la imagen al arrancar.
//! `Recrear.exe --autoprueba IMAGEN CARPETA [--comprobar]` es la prueba real del programa instalado: abre la ventana de
//! verdad, carga la imagen, pulsa «Recrear», exporta SVG, PNG y .zip (con --comprobar, además «Comprobar este equipo»),
//! hace una captura de la ventana, escribe `informe.json` y se cierra.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod prueba_grosor;
use eframe::egui;
use recrear_app::app::{App, Formato};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(PartialEq)]
enum Paso { Abriendo, Recreando, Texto, Comprobando, Inspeccion(u8), Captura, Esperando, Fin }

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
    texto: bool,
    grosor: bool,
    inspeccion: bool,
    area_inicial: egui::Rect,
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
            campos.push(format!("\"motor\":{},\"quedan\":{},\"quedan_svg\":{},\"ms\":{},\"corregidos\":{}", json(&format!("{:?}", r.motor)), r.quedan, r.quedan_svg.map_or_else(|| "null".to_owned(), |n| n.to_string()), r.ms, r.corregidos));
        }
        campos.push(format!("\"distintos\":{}", self.app.distintos()));
        if self.texto {
            let lineas = self.app.estudio().filter(|_| self.grosor).map_or_else(|| self.app.lineas_texto().len(), |e| e.sc.cajas.iter().filter(|c| c.is_doc && !c.del).count());
            campos.push(format!("\"lineas_texto\":{lineas}"));
        }
        if self.grosor && let Some(est) = self.app.estudio() && let Some(recrear_estudio::Ref::C(i)) = est.sel.first() {
            campos.push(format!("\"grosor\":{}", est.sc.cajas[*i].peso()));
        }
        campos.push(format!("\"comparador\":{}", json(&recrear_nucleo::comparar::instalado().unwrap_or_else(|| "CPU".into()))));
        campos.push(format!("\"aviso\":{}", json(self.app.aviso())));
        let mut ok = error.is_none() && self.app.recreacion().map(|r| r.quedan == 0 && r.quedan_svg == Some(0)).unwrap_or(false) && self.app.distintos() == 0;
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
    // Simular rueda durante un arrastre dentro de la ventana de autoprueba.
    fn raw_input_hook(&mut self, _: &egui::Context, raw: &mut egui::RawInput) {
        let Paso::Inspeccion(n) = self.paso else {return};
        // Una apertura de panel puede ejecutar varias pasadas de diseño en un
        // mismo fotograma. Avanzar solo cuando se recibe una entrada nueva.
        self.paso = Paso::Inspeccion(n + 1);
        if n == 0 { return; }
        use egui::{Event, PointerButton, Modifiers, vec2};
        let r = self.area_inicial;
        let inicio = if self.grosor { r.center() } else { r.center() - vec2(0.,r.height()*0.18) };
        let fin = inicio + vec2(r.width().min(900.) * 0.135,0.);
        let boton = |pos,pressed| Event::PointerButton {pos,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE};
        match n {
            1..=2 => raw.events.push(Event::PointerMoved(inicio)),
            3 => raw.events.extend([Event::PointerMoved(inicio), Event::Zoom(if self.grosor { 2. } else { 4. })]),
            4 => raw.events.push(boton(inicio,true)),
            5 => raw.events.extend([Event::PointerMoved(fin), Event::MouseWheel {
                unit:egui::MouseWheelUnit::Point,delta:vec2(0.,45.),phase:egui::TouchPhase::Move,
                source:egui::MouseWheelSource::Unknown, modifiers:Modifiers::NONE }]),
            8 => raw.events.push(boton(fin,false)),
            _ => raw.events.push(Event::PointerMoved(fin)),
        }
    }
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
                if self.app.ruta_proyecto().is_some(){
                    let ensayo=(||->Result<(),String>{
                        if let Some(est)=self.app.estudio(){
                            recrear_app::nativa::guardar_copia(&self.salida.join("escena.rgba"),&est.lienzo.px)?;
                            recrear_app::nativa::guardar_copia(&self.salida.join("escena.svg"),recrear_estudio::svg::svg(est).as_bytes())?;
                        }
                        let salida=self.salida.join("reabierto.recrear");
                        if salida.exists(){return Err("Elige una carpeta nueva para la prueba.".into());}
                        self.app.guardar_proyecto_en(&salida)
                    })();
                    if let Err(e)=ensayo{return self.terminar(&ctx,Some(e));}
                    self.paso=Paso::Captura;
                    return;
                }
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
                if self.inspeccion && !self.texto && !self.comprobar { self.paso = Paso::Inspeccion(0); return; }
                if self.texto {
                    self.app.editar_texto(&ctx);
                    self.paso = Paso::Texto;
                    return;
                }
                if self.comprobar { self.app.comprobar_equipo(&ctx); self.paso = Paso::Comprobando; } else { self.paso = Paso::Captura; }
            }
            Paso::Texto if !self.app.ocupado() => {
                if self.app.lineas_texto().is_empty() {
                    return self.terminar(&ctx, Some(format!("Sin líneas editables. {}", self.app.aviso())));
                }
                if let Err(e) = self.app.exportar_en(Formato::SvgTexto, &self.salida.join("texto-editable.svg")) {
                    return self.terminar(&ctx, Some(e));
                }
                if self.grosor && let Err(e) = prueba_grosor::ejecutar(&mut self.app, &self.salida) {
                    return self.terminar(&ctx, Some(e));
                }
                if self.grosor && self.inspeccion && !self.comprobar {
                    self.app.vista_estudio_mut().comparar(true);
                    self.paso = Paso::Inspeccion(0);
                    return;
                }
                if self.comprobar { self.app.comprobar_equipo(&ctx); self.paso = Paso::Comprobando; } else { self.paso = Paso::Captura; }
            }
            Paso::Comprobando if !self.app.ocupado() => {
                if self.app.informe_equipo().is_none() { return self.terminar(&ctx, Some(format!("la comprobación no terminó: {}", self.app.aviso()))); }
                self.paso = Paso::Captura;
            }
            Paso::Inspeccion(n) => {
                if n <= 3 {
                    self.area_inicial = if self.grosor && let Some(est) = self.app.estudio() {
                        let v = self.app.vista_estudio();
                        egui::Rect::from_min_max(v.a_pantalla(0., 0.), v.a_pantalla(est.lienzo.w as f64, est.lienzo.h as f64))
                    } else { self.app.rect_imagen() };
                }
                if n >= 15 {
                    let (ancho, corte, minimo) = if self.grosor && let Some(est) = self.app.estudio() {
                        let v = self.app.vista_estudio();
                        if !matches!(est.sel.first(), Some(recrear_estudio::Ref::C(_))) {
                            return self.terminar(&ctx, Some("Se perdió la selección al comparar.".into()));
                        }
                        ((v.k * est.lienzo.w as f64) as f32, v.corte_comparacion().unwrap_or_default(), 2.)
                    } else { (self.app.rect_imagen().width(), self.app.corte(), 4.) };
                    let escala = ancho / self.area_inicial.width();
                    let _ = std::fs::write(self.salida.join("inspeccion.txt"),format!("Zoom relativo {escala}, divisor {corte}"));
                    if !escala.is_finite() || escala <= minimo || !(0.51..0.98).contains(&corte) {
                        return self.terminar(&ctx, Some("No se aplicó el zoom simultáneo al divisor.".into()));
                    }
                    self.paso = Paso::Captura;
                }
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

struct CapturaUnificada {
    app: App,
    destino: PathBuf,
    inicio: std::time::Instant,
    imagen: Arc<Mutex<Option<Arc<egui::ColorImage>>>>,
    estable: usize,
}
impl eframe::App for CapturaUnificada {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.app.ui(ui, frame);
        if let Some(im) = self.imagen.lock().unwrap().take() {
            let rgba: Vec<u8> = im.pixels().iter().flat_map(|p| p.to_array()).collect();
            let [w,h] = im.resolution();
            if let Err(e) = png(&self.destino.join("ventana.png"),w,h,&rgba) {
                let _ = std::fs::write(self.destino.join("error.txt"), e.to_string());
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if self.inicio.elapsed().as_secs()>90 {
            let _ = std::fs::write(self.destino.join("error.txt"),format!("El lienzo no pudo capturarse. {}",self.app.aviso()));
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if self.app.lienzo_preparado() {
            self.estable+=1;
            if self.estable==4 {
                let recibida=self.imagen.clone();
                ctx.request_screenshot(move |im| *recibida.lock().unwrap()=Some(im));
            }
        } else if self.estable<4 {
            self.estable=0;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(32));
    }
}

fn main() -> eframe::Result {
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    if args.get(1).is_some_and(|a| a=="--probar-unificado" || a=="--probar-ornamento") {
        if args.len()!=4 { std::process::exit(2); }
        let salida=PathBuf::from(&args[3]);
        if salida.exists(){ std::process::exit(2); }
        let probar = if args[1]=="--probar-ornamento" { App::probar_ornamento } else { App::probar_unificado };
        let r=recrear_nucleo::entrada::atrapar(|| probar(std::path::Path::new(&args[2]),&salida));
        if let Err(e)=r.unwrap_or_else(|_|Err("Pánico durante el recorrido de prueba.".into())) {
            let _=std::fs::write(salida.join("error.txt"),&e);
            eprintln!("{e}");std::process::exit(2);
        }
        return Ok(());
    }
    if args.get(1).is_some_and(|a| a=="--capturar-unificado") {
        if !matches!(args.len(),4|6) {std::process::exit(2);}
        let salida=PathBuf::from(&args[3]);
        if std::fs::create_dir(&salida).is_err(){std::process::exit(2);}
        let medida=|i:usize,def:u32| args.get(i).and_then(|s|s.to_string_lossy().parse::<u32>().ok()).unwrap_or(def).clamp(320,4096) as f32;
        let viewport=egui::ViewportBuilder::default().with_title("Recrear").with_inner_size([medida(4,1280),medida(5,820)])
            .with_drag_and_drop(true).with_active(false).with_taskbar(false).with_position([-16000.,-16000.]);
        let opciones=eframe::NativeOptions {viewport,persist_window:false,..Default::default()};
        let destino=salida.clone();
        let mut app=App::default();
        app.inicial=Some(PathBuf::from(&args[2]));
        let r=eframe::run_native("Recrear",opciones,Box::new(move |_|Ok(Box::new(CapturaUnificada{
            app,destino,inicio:std::time::Instant::now(),imagen:Arc::new(Mutex::new(None)),estable:0
        }))));
        if let Err(e)=&r {let _=std::fs::write(salida.join("error.txt"),e.to_string());}
        if !salida.join("ventana.png").is_file(){std::process::exit(2);}
        return r;
    }
    if args.get(1).is_some_and(|a|a=="--probar-taller") {
        if args.len()!=4 {std::process::exit(2);}
        if let Err(e)=recrear_app::creativo::comprobar(std::path::Path::new(&args[2]),std::path::Path::new(&args[3])) {
            eprintln!("{e}");std::process::exit(2);
        }
        return Ok(());
    }
    if args.get(1).is_some_and(|a| {
        a == "--capas" || a == "--capas-regiones" || a == "--medir-capas" || a == "--medir-cruces"
            || a == "--comparar-limites" || a == "--capas-solapes" || a == "--medir-solapes"
            || a == "--capas-optico" || a == "--medir-optico"
    }) {
        let resultado = (|| -> Result<(), String> {
            let entero = |i: usize, por_defecto: usize| -> Result<usize, String> {
                args.get(i).map_or(Ok(por_defecto), |v| v.to_string_lossy().parse::<usize>().map_err(|_|"Se esperaba un entero positivo.".to_string()))
            };
            if args[1] == "--comparar-limites" {
                if !(5..=9).contains(&args.len()) {
                    return Err("Usa --comparar-limites entrada referencia.png salida.json [máximo de capas] [solapes|optico|objetos|regiones|cruces|detalle|variacional|figura|interiores] [página desde 1] [ppp]".into());
                }
                let metodo = args.get(6).map_or(Ok("objetos"), |s| s.to_str().ok_or("Método incorrecto."))?;
                let ppp = args.get(8).map(|v| v.to_string_lossy().replace(',', ".").parse::<f64>()
                    .map_err(|_| "Resolución en píxeles por pulgada inválida.".to_string())).transpose()?;
                return recrear_app::capas::comparar_con_escala(
                    std::path::Path::new(&args[2]),
                    std::path::Path::new(&args[3]),
                    std::path::Path::new(&args[4]),
                    entero(5, 8)?,
                    metodo,
                    entero(7, 1)?.checked_sub(1).ok_or("La primera página es la 1.")?,
                    ppp,
                );
            }
            if !(4..=6).contains(&args.len()) {
                return Err("Usa --capas, --capas-solapes, --capas-optico o --capas-regiones entrada salida.psd [máximo de capas] [página desde 1] o --medir-capas, --medir-solapes, --medir-optico o --medir-cruces entrada salida.json [máximo de capas] [página desde 1]".into());
            }
            let pagina=entero(5,1)?.checked_sub(1).ok_or("La primera página es la 1.")?;
            let entrada = std::path::Path::new(&args[2]);
            let salida = std::path::Path::new(&args[3]);
            if args[1] == "--capas-optico" {
                return recrear_app::capas::guardar_optico(entrada, salida, entero(4, 32)?, pagina);
            }
            if args[1] == "--medir-optico" {
                return recrear_app::capas::medir_optico(entrada, salida, entero(4, 32)?, pagina);
            }
            let maximo = entero(4, if args[1] == "--capas-solapes" || args[1] == "--medir-solapes" {32} else {8})?;
            if args[1] == "--capas-solapes" {
                return recrear_app::capas::guardar_solapes(entrada, salida, maximo, pagina);
            }
            if args[1] == "--medir-solapes" {
                return recrear_app::capas::medir_solapes(entrada, salida, maximo, pagina);
            }
            if args[1] == "--medir-cruces" {
                return recrear_app::capas::medir_cruces(entrada, salida, maximo, pagina);
            }
            if args[1] == "--medir-capas" {
                return recrear_app::capas::medir(entrada, salida, maximo, pagina);
            }
            recrear_app::capas::guardar_con_modo(entrada, salida, maximo, pagina, args[1] != "--capas-regiones")
        })();
        if let Err(e)=resultado {eprintln!("{e}");std::process::exit(2);}
        return Ok(());
    }
    if !cfg!(feature="solo-capas") { recrear_nucleo::cpu::relanzar_si_conviene(); }
    recrear_nucleo::equipo::iniciar();
    let titulo=if cfg!(feature="solo-capas") {"Recrear · Capas"}else{"Recrear"};
    let tamano = if cfg!(feature="solo-capas") { [1100.0, 620.0] } else { [1280.0, 820.0] };
    let mut viewport = egui::ViewportBuilder::default().with_title(titulo).with_inner_size(tamano).with_drag_and_drop(true);
    let segundo_plano = args.get(1).is_some_and(|a|a=="--autoprueba") && args.iter().any(|a|a=="--segundo-plano");
    if !args.get(1).is_some_and(|a|a=="--autoprueba") {
        viewport=viewport.with_maximized(true);
    } else if segundo_plano {
        viewport=viewport.with_active(false).with_taskbar(false).with_position([-16000.,-16000.]);
    }
    let opciones = eframe::NativeOptions { viewport, persist_window: !segundo_plano, ..Default::default() };
    if !cfg!(feature="solo-capas") && args.get(1).map(|a| a == "--autoprueba").unwrap_or(false) && args.len() >= 4 {
        let salida = PathBuf::from(&args[3]);
        let comprobar = args.iter().any(|a| a == "--comprobar");
        let grosor = args.iter().any(|a| a == "--grosor");
        let inspeccion = args.iter().any(|a| a == "--inspeccion");
        let texto = grosor || args.iter().any(|a| a == "--texto");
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
            app, salida, paso: Paso::Abriendo, t0: std::time::Instant::now(), captura: Arc::new(Mutex::new(None)), gpu: String::new(), cuadros: 0, comprobar, texto, grosor, inspeccion, area_inicial:egui::Rect::NOTHING, rgb }))));
        if let Err(e) = &r { let _ = std::fs::write(s2.join("informe.json"), format!("{{\"ok\":false,\"error\":{}}}\n", json(&e.to_string()))); }
        return r;
    }
    // un pánico que llegue hasta aquí cierra la app: queda anotado (fecha, mensaje y sitio) para poder diagnosticarlo
    let previo = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |i| { recrear_app::trabajo::anotar_fallo(&format!("pánico: {i}")); previo(i); }));
    if !cfg!(feature="solo-capas"){arrancar_gpu();}
    eframe::run_native(titulo, opciones, Box::new(move |_cc| {
        let mut app = App::default();
        if let Some(p) = args.get(1) { app.inicial = Some(p.into()); }
        Ok(Box::new(app))
    }))
}
