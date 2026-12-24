//! Recorrido de la interfaz nativa con entradas egui y archivos locales.
use super::App;
use egui::{Event, Key, Modifiers, pos2, vec2};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};

struct Sesion {
    ctx: egui::Context,
    app: App,
    cuadros: usize,
}

impl Sesion {
    fn nueva() -> Self {
        Self {
            app: App::default(),
            ctx: Default::default(),
            cuadros: 0,
        }
    }
    fn editor(&self) -> Result<&crate::creativo::Taller, String> {
        self.app
            .edicion
            .as_ref()
            .ok_or_else(|| format!("El editor no está activo. {}", self.app.aviso()))
    }
    fn cuadro(&mut self, events: Vec<Event>) {
        let entrada = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                vec2(1280., 820.),
            )),
            events,
            ..Default::default()
        };
        let _ = self.ctx.run_ui(entrada, |ui| self.app.interfaz(ui));
        self.cuadros += 1;
    }
    fn esperar(&mut self) -> Result<(), String> {
        let inicio = Instant::now();
        loop {
            self.cuadro(vec![]);
            if self.app.lienzo_preparado() {
                break;
            }
            if !self.app.ocupado() && self.app.documento().is_none() && self.cuadros > 4 {
                return Err(format!("No se abrió la entrada. {}", self.app.aviso()));
            }
            if inicio.elapsed() > Duration::from_secs(90) {
                return Err(format!(
                    "El editor no completó el render. {}",
                    self.app.aviso()
                ));
            }
            std::thread::sleep(Duration::from_millis(12));
        }
        self.cuadro(vec![]);
        Ok(())
    }
    fn tecla(&mut self, key: Key, ctrl: bool) {
        let modifiers = if ctrl {
            Modifiers::CTRL | Modifiers::COMMAND
        } else {
            Modifiers::NONE
        };
        let evento = |pressed| Event::Key {
            key,
            physical_key: Some(key),
            pressed,
            repeat: false,
            modifiers,
        };
        self.cuadro(vec![Event::ModifiersChanged(modifiers), evento(true)]);
        self.cuadro(vec![
            evento(false),
            Event::ModifiersChanged(Modifiers::NONE),
        ]);
    }
    fn trazo(&mut self, desde: egui::Pos2, hasta: egui::Pos2) {
        let boton = |pos, pressed| Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.cuadro(vec![Event::PointerMoved(desde)]);
        self.cuadro(vec![boton(desde, true)]);
        self.cuadro(vec![Event::PointerMoved(hasta)]);
        self.cuadro(vec![boton(hasta, false)]);
    }
    fn editar(&mut self) -> Result<(), String> {
        self.tecla(Key::B, false);
        self.trazo(pos2(440., 400.), pos2(515., 417.));
        self.tecla(Key::T, false);
        self.app
            .edicion
            .as_mut()
            .ok_or("No se añadió texto")?
            .recorrido_grosor()?;
        self.tecla(Key::M, false);
        self.tecla(Key::P, false);
        for p in [pos2(382., 445.), pos2(502., 380.), pos2(645., 437.)] {
            self.trazo(p, p + vec2(18., 6.));
        }
        self.tecla(Key::V, false);
        self.tecla(Key::C, false);
        self.app
            .edicion
            .as_mut()
            .ok_or("Se perdió la edición")?
            .recorrido_vista();
        let previo = self.editor()?.recorrido_pixeles()?;
        self.tecla(Key::ArrowRight, false);
        if self.editor()?.recorrido_pixeles()? == previo {
            return Err("La flecha no desplazó la capa tipográfica".into());
        }
        self.tecla(Key::Z, true);
        if self.editor()?.recorrido_pixeles()? != previo {
            return Err("Deshacer no recuperó el estado anterior".into());
        }
        self.esperar()?;
        let d = self.editor()?.recorrido_resumen()?;
        if d["motivos"] != 1
            || d["pinceladas"] != 1
            || d["nodos"] != 3
            || d["grosor"].as_f64() != Some(405.)
            || d["rehacer"] != 1
            || d["comparar"] != true
            || d["deshacer"].as_u64().unwrap_or(0) < 6
        {
            return Err(format!("Falta alguna operación de la interfaz. {d}"));
        }
        Ok(())
    }
}

impl App {
    pub fn lienzo_preparado(&self) -> bool {
        !self.ocupado() && self.edicion.as_ref().is_some_and(|t| t.recorrido_listo())
    }

    pub fn probar_ornamento(entrada: &Path, destino: &Path) -> Result<(), String> {
        let inicio = Instant::now();
        fs::create_dir(destino).map_err(|e| e.to_string())?;
        let mut s = Sesion::nueva();
        s.app.inicial = Some(entrada.to_owned());
        s.esperar()?;
        s.editor()?.comprobar_foto_unica()?;
        let original = Sha256::digest(s.editor()?.recorrido_pixeles()?);
        let reloj = Instant::now();
        let ajuste = s
            .app
            .edicion
            .as_mut()
            .ok_or("Falta el editor")?
            .ajustar_curva()?;
        let segundos_ajuste = reloj.elapsed().as_secs_f64();
        s.esperar()?;
        let curva = s.editor()?.comprobar_curva()?;
        let huella = s.editor()?.recorrido_huella()?;
        let antes = s.editor()?.recorrido_pixeles()?;
        let ruta = destino.join("Curva.recrear");
        s.app.guardar_proyecto_en(&ruta)?;
        drop(s);

        let mut vuelta = Sesion::nueva();
        vuelta.app.abrir_proyecto_en(&vuelta.ctx, &ruta)?;
        vuelta.esperar()?;
        let t = vuelta.editor()?;
        if t.comprobar_curva()? != curva
            || t.recorrido_huella()? != huella
            || t.recorrido_pixeles()? != antes
        {
            return Err("La ecuación, la sesión o los píxeles cambiaron al reabrir.".into());
        }
        let salidas = t.exportar_curva_verificada(destino, &antes)?;
        vuelta.tecla(Key::Z, true);
        vuelta.editor()?.comprobar_foto_unica()?;
        if Sha256::digest(vuelta.editor()?.recorrido_pixeles()?) != original {
            return Err("Deshacer no recuperó los píxeles de la referencia.".into());
        }
        vuelta.tecla(Key::Y, true);
        let t = vuelta.editor()?;
        if t.comprobar_curva()? != curva
            || t.recorrido_huella()? != huella
            || t.recorrido_pixeles()? != antes
        {
            return Err("Rehacer no recuperó la curva inicial.".into());
        }
        // Segunda pasada desde los eventos del editor. Ejercita el hilo de
        // ajuste y comprueba que la ruta interactiva produce el mismo modelo.
        vuelta.tecla(Key::Z, true);
        vuelta.editor()?.comprobar_foto_unica()?;
        let modificadores = Modifiers::SHIFT;
        for pressed in [true, false] {
            vuelta.cuadro(vec![
                Event::ModifiersChanged(modificadores),
                Event::Key {
                    key: Key::G,
                    physical_key: Some(Key::G),
                    pressed,
                    repeat: false,
                    modifiers: modificadores,
                },
            ]);
        }
        vuelta.cuadro(vec![Event::ModifiersChanged(Modifiers::NONE)]);
        vuelta.esperar()?;
        if vuelta.editor()?.comprobar_curva()? != curva
            || vuelta.editor()?.recorrido_pixeles()? != antes
        {
            return Err("La reconstrucción interactiva difiere del primer ajuste.".into());
        }
        vuelta.tecla(Key::Z, true);
        vuelta.editor()?.comprobar_foto_unica()?;
        vuelta.tecla(Key::G, false);
        if vuelta.editor()?.recorrido_resumen()?["capas"] != 2 {
            return Err("El atajo G no creó la curva manual.".into());
        }
        let informe = json!({
            "atajos_verificados":true,"ok": true, "ajuste": ajuste, "curva": curva, "salidas": salidas,
            "diferencias_al_reabrir": 0, "deshacer_verificado": true, "rehacer_verificado": true,
            "sha256_estado": huella, "sha256_rgba": format!("{:x}", Sha256::digest(&antes)),
            "segundos_ajuste": segundos_ajuste, "segundos": inicio.elapsed().as_secs_f64()
        });
        fs::write(
            destino.join("control.json"),
            serde_json::to_vec_pretty(&informe).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())
    }

    pub fn probar_unificado(entrada: &Path, destino: &Path) -> Result<(), String> {
        let inicio = Instant::now();
        let io = |e: std::io::Error| e.to_string();
        fs::create_dir(destino).map_err(io)?;
        let proyecto = entrada
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("recrear"));
        let mut s = Sesion::nueva();
        s.app.inicial = Some(entrada.to_owned());
        s.esperar()?;
        let paginas = s.app.documento().ok_or("Falta el documento")?.paginas;
        if !proyecto {
            if paginas > 1 {
                for pagina in [1, 0] {
                    s.app.abrir_pagina(&s.ctx, pagina);
                    s.esperar()?;
                    if !s.app.documento().is_some_and(|d| d.pagina == pagina) {
                        return Err("No se cambió la página".into());
                    }
                }
            }
            s.editar()?;
        }
        let datos = s.editor()?.recorrido_resumen()?;
        let antes = s.editor()?.recorrido_pixeles()?;
        let huella = s.editor()?.recorrido_huella()?;
        let ruta = destino.join("Composicion.recrear");
        s.app.guardar_proyecto_en(&ruta)?;
        if !proyecto {
            s.tecla(Key::S, true);
            if s.app.ruta_proyecto() != Some(ruta.as_path()) || s.app.ocupado() {
                return Err("Ctrl+S no mantuvo el proyecto activo".into());
            }
        }
        let cuadros = s.cuadros;
        drop(s);
        let mut vuelta = Sesion::nueva();
        vuelta.app.abrir_proyecto_en(&vuelta.ctx, &ruta)?;
        vuelta.esperar()?;
        let t = vuelta.editor()?;
        let despues = t.recorrido_pixeles()?;
        let distintos = antes
            .chunks_exact(4)
            .zip(despues.chunks_exact(4))
            .filter(|(a, b)| a != b)
            .count();
        if distintos != 0
            || antes.len() != despues.len()
            || datos != t.recorrido_resumen()?
            || huella != t.recorrido_huella()?
        {
            return Err(format!(
                "La reapertura no recuperó la sesión. Cambiaron {distintos} píxeles. Antes {datos}. Después {}",
                t.recorrido_resumen()?
            ));
        }
        let sha = format!("{:x}", Sha256::digest(&despues));
        let mut cotejado = false;
        if proyecto
            && entrada.file_name() == ruta.file_name()
            && let Some(carpeta) = entrada.parent()
        {
            let previo = carpeta.join("control.json");
            if previo.is_file() {
                let contenido = fs::read(previo).map_err(io)?;
                let control: Value =
                    serde_json::from_slice(&contenido).map_err(|e| e.to_string())?;
                if control["sha256_rgba"] != sha || control["sha256_estado"] != huella {
                    return Err("El segundo proceso obtuvo una escena diferente".into());
                }
                cotejado = true;
            }
        }
        let archivos = t.recorrido_exportar(destino, &despues, !proyecto)?;
        let rehacer = datos["rehacer"].as_u64().unwrap_or(0) > 0;
        if rehacer {
            vuelta.tecla(Key::Y, true);
            if vuelta.editor()?.recorrido_huella()? == huella
                || (!proyecto && vuelta.editor()?.recorrido_pixeles()? == antes)
            {
                return Err("No se recuperó el historial pendiente de rehacer".into());
            }
            vuelta.tecla(Key::Z, true);
            if vuelta.editor()?.recorrido_huella()? != huella
                || vuelta.editor()?.recorrido_pixeles()? != antes
            {
                return Err("Rehacer y deshacer no recuperaron la composición".into());
            }
        }
        let tmp = destino.join("truncado.recrear");
        let mut bytes = fs::read(&ruta).map_err(io)?;
        bytes.truncate(bytes.len() / 2);
        fs::write(&tmp, &bytes).map_err(io)?;
        let rechazo = vuelta.app.abrir_proyecto_en(&vuelta.ctx, &tmp).is_err();
        fs::remove_file(tmp).map_err(io)?;
        if !rechazo || vuelta.editor()?.recorrido_huella()? != huella {
            return Err("No se protegió el proyecto activo frente al archivo incompleto".into());
        }
        let mut separacion = Value::Null;
        if !proyecto && std::env::var_os("RECREAR_PROBAR_SEPARACION").is_some() {
            let d = vuelta.app.documento().ok_or("Falta la imagen")?;
            let mut capa = crate::creativo::Taller::iniciar(d)?;
            let antes = capa.render()?;
            let dividir = capa.preparar_division(crate::capas::Metodo::Solapes, 16)?;
            let tarea = dividir()?;
            capa.aplicar_division(tarea)?;
            let n = capa.recorrido_resumen()?["capas"].as_u64().unwrap_or(0);
            let reabierta = crate::creativo::Taller::cargar_estado(&capa.estado()?)?;
            if n < 2 || antes != reabierta.render()? {
                return Err("La separación no se conservó".into());
            }
            separacion = json!({"capas":n,"diferencias_al_reabrir":0});
        }
        let informe = json!({"ok":true,"separacion":separacion,"escena":datos,"cuadros":cuadros+vuelta.cuadros,"paginas":paginas,
            "diferencias_al_reabrir":distintos,"rehacer_verificado":rehacer,"truncado_rechazado":rechazo,
            "cotejo_anterior":cotejado,"sha256_estado":huella,"sha256_rgba":sha,"salidas":archivos,
            "segundos":inicio.elapsed().as_secs_f64()});
        fs::write(
            destino.join("control.json"),
            serde_json::to_vec_pretty(&informe).map_err(|e| e.to_string())?,
        )
        .map_err(io)
    }
}
