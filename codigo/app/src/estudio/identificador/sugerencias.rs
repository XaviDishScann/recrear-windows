//! La comparación solo usa imágenes públicas del catálogo y el recorte en memoria.
//! Cada consulta tiene su propio canal. Al cambiar de recorte se descartan también
//! los resultados que lleguen tarde, sin reutilizar medidas de otras páginas.
use super::{
    Candidata, coincidencia, egui,
    glifos::{Linea, Patron},
    identificar,
    local::Local,
    trabajo,
};
use recrear_texto::tess::Lector;
use std::sync::mpsc::{self, Receiver, TryRecvError};

enum Mensaje {
    Original(Linea),
    Referencia(usize, Option<Patron>),
    Aviso(&'static str),
    Fin,
}

#[derive(Default)]
pub(super) struct Similitudes {
    pendiente: Option<Receiver<Mensaje>>,
    original: Option<Linea>,
    texto: String,
    sugeridas: Vec<Option<Patron>>,
    aviso: &'static str,
    iniciado: bool,
}

impl Similitudes {
    fn iniciar(&mut self, ctx: &egui::Context, png: &[u8], lista: &[Candidata], texto: &str) {
        if identificar::sin_red() || self.pendiente.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        let png = png.to_vec();
        let lista = lista.to_vec();
        *self = Self {
            pendiente: Some(rx),
            texto: texto.to_owned(),
            iniciado: true,
            ..Self::default()
        };
        std::thread::spawn(move || {
            let enviar = |mensaje| {
                let ok = tx.send(mensaje).is_ok();
                ctx.request_repaint();
                ok
            };
            let Ok(mut lector) =
                Lector::nuevo(&trabajo::carpetas_texto().1.to_string_lossy(), "eng")
            else {
                enviar(Mensaje::Aviso(
                    "Falta el lector de inglés para comparar las muestras.",
                ));
                return;
            };
            let Some(original) = Linea::leer(&png, &mut lector) else {
                enviar(Mensaje::Aviso(
                    "No se pudo aislar la tinta. Recorta una sola línea con buen contraste.",
                ));
                return;
            };
            if !enviar(Mensaje::Original(original)) {
                return;
            }
            identificar::descargar_muestras(&lista, |i, pngs| {
                let patron = pngs
                    .iter()
                    .any(Option::is_some)
                    .then(|| Patron::extraer(&pngs, &mut lector));
                enviar(Mensaje::Referencia(i, patron))
            });
            enviar(Mensaje::Fin);
        });
    }

    fn recibir(&mut self) {
        while let Some(rx) = &self.pendiente {
            match rx.try_recv() {
                Ok(Mensaje::Original(l)) => {
                    if self.texto.trim().is_empty() {
                        self.texto = l.lectura.clone();
                    }
                    self.original = Some(l);
                }
                Ok(Mensaje::Referencia(i, p)) if i == self.sugeridas.len() => {
                    self.sugeridas.push(p)
                }
                Ok(Mensaje::Fin) => self.pendiente = None,
                Ok(Mensaje::Aviso(e)) => {
                    self.aviso = e;
                    self.pendiente = None;
                }
                Err(TryRecvError::Empty) => break,
                _ => {
                    self.aviso = "La medición se interrumpió.";
                    self.pendiente = None;
                }
            }
        }
    }

    fn fila(&self, ui: &mut egui::Ui, i: usize, c: &Candidata, local: &Local) {
        let referencia = self.sugeridas.get(i);
        let patron = referencia.and_then(Option::as_ref);
        let medida = patron.and_then(|p| p.comparar(self.original.as_ref()?, &self.texto));
        let ajuste = local
            .coincidencia_local(&c.nombre)
            .filter(|_| self.original.is_none() || self.texto.trim() == local.texto.trim());
        ui.push_id(i,|ui|{
            ui.horizontal_wrapped(|ui|{
                if let Some(m)=&medida {
                    let n=m.letras.chars().count();
                    let detalle=format!("{} de {} caracteres distintos comparados · {}",n,m.total,m.letras);
                    ui.strong(coincidencia::porcentaje(m.valor)).on_hover_text(&detalle);
                    ui.weak(format!("{n}/{}",m.total)).on_hover_text(detalle);
                } else if let Some(a)=ajuste {
                    ui.strong(format!("{} local",coincidencia::ajuste(a.error)))
                        .on_hover_text("Ajuste de tinta con una fuente local del mismo nombre y estilo, medido en la línea actual.");
                } else {
                    let estado=if self.pendiente.is_some() && referencia.is_none(){
                        "Midiendo…"
                    }else if !self.iniciado {
                        "Sin medir"
                    }else if self.original.as_ref().is_none_or(|l|!l.valida(&self.texto)){
                        "Revisar recorte"
                    }else if patron.is_some_and(Patron::vacio){
                        "Muestra ilegible"
                    }else if patron.is_some(){
                        "Sin letras comunes"
                    }else{
                        "Sin muestra"
                    };
                    ui.weak(estado);
                }
                if c.url.is_empty(){ui.strong(&c.nombre);}else{ui.hyperlink_to(&c.nombre,&c.url);}
                if ui.small_button("Copiar nombre").clicked(){ui.ctx().copy_text(c.nombre.clone());}
            });
            ui.horizontal_wrapped(|ui|{
                ui.weak(format!("{} · {}",c.sitio,c.licencia));
                if let (Some(a), Some(_))=(ajuste,&medida) {
                        ui.weak(format!("Ajuste local {}",coincidencia::ajuste(a.error)));
                    }
            });
        });
    }

    pub(super) fn mostrar(
        &mut self,
        ui: &mut egui::Ui,
        lista: &[Candidata],
        png: &[u8],
        local: &Local,
        automatico: bool,
    ) {
        ui.separator();
        ui.strong("Sugerencias de WhatFontIs");
        ui.label("Similitud visual medida por Recrear. La fracción indica cuántos caracteres distintos se compararon.");
        let disponible = lista.iter().any(|c| c.muestras.iter().any(Option::is_some));
        if !disponible {
            ui.weak("Sin muestras públicas disponibles. Puedes medir las fuentes instaladas en Comparar con fuentes locales.");
        } else if !self.iniciado && automatico {
            self.iniciar(ui.ctx(), png, lista, &local.texto);
        }
        self.recibir();
        if let Some(l) = &self.original {
            ui.label(
                "Verifica el texto del recorte. Puedes corregirlo sin volver a consultar la API.",
            );
            ui.add(
                egui::TextEdit::singleline(&mut self.texto)
                    .char_limit(160)
                    .hint_text("Transcribe la línea del original")
                    .desired_width(f32::INFINITY),
            )
            .accessible_name("Texto para comparar con las muestras de WhatFontIs");
            if !l.valida(&self.texto) {
                ui.colored_label(ui.visuals().warn_fg_color,"El número de caracteres no coincide con el recorte. Revisa el texto o selecciona otra línea.");
            }
        }
        if !self.aviso.is_empty() {
            ui.label(self.aviso);
        }
        if self.pendiente.is_some() {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(format!(
                    "Midiendo {} de {}…",
                    self.sugeridas.len(),
                    lista.len()
                ));
            });
        } else if disponible
            && (!self.iniciado
                || self.sugeridas.len() != lista.len()
                || self.sugeridas.iter().any(Option::is_none))
        {
            let boton = if self.iniciado {
                "Reintentar muestras"
            } else {
                "Medir con muestras públicas"
            };
            if ui
                .button(boton)
                .on_hover_text(
                    "Descarga los ejemplos de letras sin reenviar el recorte ni la clave.",
                )
                .clicked()
            {
                let texto = if self.iniciado {
                    self.texto.clone()
                } else {
                    local.texto.clone()
                };
                self.iniciar(ui.ctx(), png, lista, &texto);
            }
        }
        ui.weak("Pasa el cursor por el porcentaje para ver los caracteres. Una muestra parcial puede dar un parecido alto con otra fuente.");
        for (i, c) in lista.iter().enumerate() {
            ui.separator();
            self.fila(ui, i, c, local);
        }
        ui.weak("Se conserva el orden de WhatFontIs. Comprueba la licencia de cada fuente antes de usarla.");
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn ejemplo() -> Vec<Candidata> {
        [
            ("Abril Fatface", "A/B/NMY_Abril-Fatface"),
            ("Lilatia", "C/F/CF_Lilatia"),
        ]
        .into_iter()
        .map(|(nombre, ruta)| Candidata {
            nombre: nombre.to_owned(),
            url: String::new(),
            sitio: "WhatFontIs".into(),
            licencia: "Comercial".into(),
            muestras: ["A", "a", "0"].map(|s| {
                Some(format!(
                    "https://d1ly52g9wjvbd2.cloudfront.net/img16/{ruta}{s}.png"
                ))
            }),
        })
        .collect()
    }

    fn etiquetas(panel: &mut Similitudes) -> Vec<String> {
        let ctx = egui::Context::default();
        let out = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.set_width(540.);
            panel.mostrar(ui, &ejemplo(), &[], &Local::default(), false);
        });
        out.shapes
            .into_iter()
            .filter_map(|s| match s.shape {
                egui::Shape::Text(t) => Some(t.galley.text().to_owned()),
                _ => None,
            })
            .collect()
    }

    #[test]
    #[ignore = "Usa los archivos públicos de ejemplo guardados en RECREAR_PRUEBA_WFI"]
    fn panel_muestra_porcentajes_y_recalcula() {
        let dir = std::path::PathBuf::from(std::env::var_os("RECREAR_PRUEBA_WFI").unwrap());
        let mut lector =
            Lector::nuevo(&trabajo::carpetas_texto().1.to_string_lossy(), "eng").unwrap();
        let mut panel = Similitudes {
            iniciado: true,
            texto: "0123456789".into(),
            ..Default::default()
        };
        for i in [0, 3] {
            let pngs = std::array::from_fn(|j| {
                Some(std::fs::read(dir.join(format!("publica{}.png", i + j))).unwrap())
            });
            panel
                .sugeridas
                .push(Some(Patron::extraer(&pngs, &mut lector)));
            if i == 0 {
                panel.original = Linea::leer(pngs[2].as_ref().unwrap(), &mut lector);
            }
        }
        let primera = etiquetas(&mut panel);
        println!("{primera:?}");
        assert!(primera.iter().any(|s| s == "100,00 %"));
        assert_eq!(primera.iter().filter(|s| s.ends_with(" %")).count(), 2);
        assert!(primera.iter().any(|s| s == "10/10"));
        panel.texto = "0".to_string();
        assert!(!etiquetas(&mut panel).iter().any(|s| s.ends_with(" %")));
        panel.texto = "ZZZZZZZZZZ".to_string();
        assert!(
            etiquetas(&mut panel)
                .iter()
                .any(|s| s == "Sin letras comunes")
        );
        panel.texto = "0123456789".to_string();
        assert_eq!(primera, etiquetas(&mut panel));
    }

    #[test]
    #[ignore = "Con red, solo GET de muestras de la documentación, sin clave ni POST"]
    fn panel_descarga_publica() {
        let ctx = egui::Context::default();
        let dir = std::path::PathBuf::from(std::env::var_os("RECREAR_PRUEBA_WFI").unwrap());
        let mut p = Similitudes::default();
        let recorte = std::fs::read(dir.join("publica2.png")).unwrap();
        p.iniciar(&ctx, &recorte, &ejemplo(), "");
        let inicio = std::time::Instant::now();
        while p.pendiente.is_some() && inicio.elapsed().as_secs() < 30 {
            std::thread::sleep(std::time::Duration::from_millis(40));
            p.recibir();
        }
        assert!(p.pendiente.is_none() && p.aviso.is_empty());
        let filas = etiquetas(&mut p);
        println!("{filas:?}");
        assert_eq!(filas.iter().filter(|s| s.ends_with(" %")).count(), 2);
        assert!(filas.iter().any(|s| s == "100,00 %"));
    }
}
