//! Capa tipográfica. Los contornos son parte del documento. Al abrir, cambiar
//! color o transformar la capa no hace falta reinstalar la fuente original.
use egui::{ComboBox, DragValue, TextEdit, Ui};
use recrear_texto::fuentes::{Catalogo, Familia};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, OnceLock};

const MAX_LETRAS: usize = 2048;
const MAX_CURVAS: usize = 8 * 1024 * 1024;

fn catalogo() -> &'static Catalogo {
    static FUENTES: OnceLock<Catalogo> = OnceLock::new();
    FUENTES.get_or_init(|| {
        let mut c = Catalogo::cargar(&crate::trabajo::carpetas_texto().0).con_sistema();
        c.familias.sort_by_cached_key(|f| f.nombre.to_lowercase());
        c
    })
}

fn principal() -> Option<&'static Arc<Familia>> {
    let c = catalogo();
    ["Inter", "Segoe UI", "Arial", "DejaVu Sans"]
        .into_iter()
        .find_map(|n| c.familia(n))
        .or_else(|| c.familias.first())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Texto {
    cadena: String,
    familia: String,
    grosor: f64,
    tamano: f64,
    espaciado: f64,
    interlineado: f64,
    cursiva: bool,
    color: [u8; 3],
    ancho: f32,
    alto: f32,
    // Guardar únicamente datos de path, sin XML ni archivos de fuente.
    d: Arc<String>,
    excede: bool,
    faltan: bool,
    sintetico: bool,
}

impl Texto {
    pub fn nueva(w: usize, h: usize) -> Self {
        let ancho = w.max(1) as f32;
        let alto = (h as f32 * 0.25).max(1.);
        let mut t = Self {
            cadena: "Texto".into(),
            familia: principal()
                .map(|f| f.nombre.clone())
                .unwrap_or_else(|| "Inter".into()),
            grosor: 400.,
            tamano: f64::from((alto * 0.55).min(ancho * 0.22).max(0.1)),
            espaciado: 0.,
            interlineado: 1.18,
            cursiva: false,
            color: [28, 30, 40],
            ancho,
            alto,
            d: Arc::default(),
            excede: false,
            faltan: false,
            sintetico: false,
        };
        if t.componer().is_err() {
            t.faltan = true;
        }
        t
    }

    /// La caja de una línea reconocida es local a su capa.
    pub fn linea(
        cadena: &str,
        familia: &str,
        grosor: f64,
        tamano: f64,
        color: [u8; 3],
        ancho: f32,
        alto: f32,
    ) -> Result<Self, String> {
        let mut t = Self::nueva(1, 1);
        t.cadena = cadena.into();
        if let Some(f) = catalogo().familia(familia) {
            t.familia = f.nombre.clone();
        }
        t.grosor = grosor;
        t.tamano = tamano;
        t.ancho = ancho;
        t.alto = alto;
        t.color = color;
        t.componer()?;
        // La caja del OCR se refiere a la tinta visible. Si se necesita
        // otra familia, conservar toda la línea al insertarla en esa caja.
        if t.excede
            && !cadena.contains('\n')
            && let Some(cara) = catalogo()
                .familia(&t.familia)
                .and_then(|f| f.cara_precisa(t.grosor, t.cursiva))
        {
            let bb = cara
                .trazo(cadena, t.tamano, 0., 0., 0.)
                .compute_tight_bounds();
            let factor = (ancho / bb.width()).min(alto / bb.height()).min(1.);
            t.tamano = (t.tamano * f64::from(factor) * 0.999).max(0.1);
            t.componer()?;
        }
        Ok(t)
    }

    pub fn cursiva_ocr(&mut self) -> Result<(), String> {
        self.cursiva = true;
        self.componer()
    }
    pub fn contenido(&self) -> &str {
        &self.cadena
    }

    pub(super) fn puede_exportar_sin_recorte(&self) -> bool {
        !self.excede
            && !self.faltan
            && self.validar()
            && (self.cadena.trim().is_empty() || !self.d.is_empty())
    }

    #[cfg(test)]
    pub(super) fn poner_local(&mut self, contenido: &str) -> Result<(), String> {
        self.cadena = contenido.into();
        self.tamano = 17.;
        self.componer()
    }

    pub(super) fn local(ancho: usize, alto: usize, color: [u8; 3]) -> Result<Self, String> {
        let mut t = Self::nueva(ancho, alto);
        t.cadena.clear();
        t.alto = alto as f32;
        t.tamano = (alto as f64 * 0.65).max(0.1);
        t.color = color;
        t.componer()?;
        Ok(t)
    }

    pub fn cambiar_grosor(&mut self, valor: f64) -> Result<(), String> {
        let mut intento = self.clone();
        intento.grosor = valor;
        intento.componer()?;
        *self = intento;
        Ok(())
    }

    fn parametros_validos(&self) -> bool {
        self.cadena.chars().count() <= MAX_LETRAS
            && !self.familia.is_empty()
            && self.familia.len() <= 1024
            && (1.0..=1000.0).contains(&self.grosor)
            && (0.1..=24_000.0).contains(&self.tamano)
            && (-2048.0..=2048.0).contains(&self.espaciado)
            && (0.2..=5.0).contains(&self.interlineado)
            && (0.01..=24_000.0).contains(&self.ancho)
            && (0.01..=24_000.0).contains(&self.alto)
    }
    pub fn validar(&self) -> bool {
        self.parametros_validos()
            && self.d.len() <= MAX_CURVAS
            && self
                .d
                .bytes()
                .all(|b| b"0123456789eE+-., MmZzLlQqCcHhVvAaSsTt".contains(&b))
    }

    fn componer(&mut self) -> Result<(), String> {
        if !self.parametros_validos() {
            return Err("Valores fuera del intervalo tipográfico.".into());
        }
        let familia = catalogo()
            .familia(&self.familia)
            .ok_or("Elige una familia disponible para editar el texto.")?;
        let cara = familia
            .cara_precisa(self.grosor, self.cursiva)
            .ok_or("No se pudo abrir esta fuente.")?;
        let mut d = String::new();
        let interlinea = self.tamano * self.interlineado;
        let centro = (self.cadena.split('\n').count() - 1) as f64 / 2.;
        let mut excede = false;
        let mut faltan = false;
        // Una línea usa su caja óptica. Para varias se mantiene una línea
        // base regular, también si un renglón solo contiene signos.
        let ascenso = cara
            .trazo("H", self.tamano, 0., 0., 0.)
            .compute_tight_bounds()
            .center_y();
        for (i, texto) in self.cadena.split('\n').enumerate() {
            if texto.trim().is_empty() {
                continue;
            }
            let texto = texto.trim_end_matches('\r');
            let corrida = cara.componer(texto, self.espaciado.abs() > 1e-9);
            faltan |= corrida.glifos.iter().any(|g| g.gid == 0);
            let forma = cara.trazo(texto, self.tamano, self.espaciado, 0., 0.);
            if forma.is_empty() || !forma.is_finite() {
                return Err("La fuente no proporciona contornos para esta línea.".into());
            }
            let bb = forma.compute_tight_bounds();
            let dx = self.ancho * 0.5 - bb.center_x();
            let dy = self.alto * 0.5 - if centro == 0. { bb.center_y() } else { ascenso }
                + ((i as f64 - centro) * interlinea) as f32;
            excede |= bb.width() > self.ancho || bb.top + dy < 0. || bb.bottom + dy > self.alto;
            let path = forma.with_offset((dx, dy)).to_svg();
            if d.len() + path.len() > MAX_CURVAS {
                return Err("Reduce la longitud de esta capa de texto.".into());
            }
            d.push_str(&path);
        }
        self.d = Arc::new(d);
        self.excede = excede;
        self.faltan = faltan;
        self.sintetico = cara.ajuste_em().abs() > 0.;
        if !self.validar() {
            return Err("El contorno de la fuente no es válido.".into());
        }
        Ok(())
    }

    pub fn svg(&self) -> String {
        if self.d.is_empty() || !self.validar() {
            return String::new();
        }
        let [r, g, b] = self.color;
        format!(r##"<path fill="#{r:02x}{g:02x}{b:02x}" d="{}"/>"##, self.d)
    }

    pub fn controles(&mut self, ui: &mut Ui) {
        let previo = self.clone();
        let disponible = catalogo().familia(&self.familia);
        if disponible.is_none() {
            ui.small("Falta la fuente. Se conservan los contornos guardados.");
        }
        ui.add_enabled(
            disponible.is_some(),
            TextEdit::multiline(&mut self.cadena)
                .desired_width(f32::INFINITY)
                .desired_rows(2)
                .char_limit(MAX_LETRAS),
        )
        .accessible_name("Texto de la capa");
        ComboBox::from_id_salt("familia-capa")
            .width(ui.available_width())
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .selected_text(&self.familia)
            .show_ui(ui, |ui| {
                let id = ui.scope_id().with("consulta-fuente");
                let mut filtro = ui
                    .ctx()
                    .data(|d| d.get_temp::<String>(id))
                    .unwrap_or_default();
                if ui
                    .add(
                        TextEdit::singleline(&mut filtro)
                            .hint_text("Buscar familia")
                            .desired_width(ui.available_width()),
                    )
                    .changed()
                {
                    ui.ctx().data_mut(|d| d.insert_temp(id, filtro.clone()));
                }
                let q = filtro.to_lowercase();
                for f in &catalogo().familias {
                    if !q.is_empty() && !f.nombre.to_lowercase().contains(&q) {
                        continue;
                    }
                    if ui
                        .selectable_label(f.nombre == self.familia, &f.nombre)
                        .clicked()
                    {
                        self.familia = f.nombre.clone();
                        self.cursiva =
                            f.pesos.is_empty() || (self.cursiva && !f.pesos_it.is_empty());
                        ui.ctx().data_mut(|d| d.remove::<String>(id));
                        ui.close();
                    }
                }
            });
        ui.add_enabled_ui(disponible.is_some(), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Tamaño");
                ui.add(
                    DragValue::new(&mut self.tamano)
                        .range(0.1..=24_000.)
                        .speed(0.1)
                        .max_decimals(2)
                        .suffix(" px"),
                )
                .accessible_name("Tamaño");
                let it = disponible.is_some_and(|f| !f.pesos_it.is_empty() && !f.pesos.is_empty());
                ui.add_enabled(it, egui::Checkbox::new(&mut self.cursiva, "Cursiva"));
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Grosor");
                ui.add(
                    DragValue::new(&mut self.grosor)
                        .range(1.0..=1000.)
                        .speed(0.25)
                        .max_decimals(2),
                )
                .accessible_name("Grosor");
                if ui.small_button("−").clicked() {
                    self.grosor = (self.grosor - 1.).max(1.)
                }
                if ui.small_button("+").clicked() {
                    self.grosor = (self.grosor + 1.).min(1000.)
                }
            });
            ui.scope(|ui| {
                ui.spacing_mut().slider_width = ui.available_width().max(50.);
                ui.add(
                    egui::Slider::new(&mut self.grosor, 1.0..=1000.)
                        .show_value(false)
                        .max_decimals(2),
                )
                .accessible_name("Deslizar grosor");
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Interletrado");
                ui.add(
                    DragValue::new(&mut self.espaciado)
                        .range(-2048.0..=2048.)
                        .speed(0.025)
                        .max_decimals(3)
                        .suffix(" px"),
                )
                .accessible_name("Interletrado");
            });
            if self.cadena.contains('\n') {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Interlínea");
                    ui.add(
                        DragValue::new(&mut self.interlineado)
                            .range(0.2..=5.)
                            .speed(0.01)
                            .max_decimals(2)
                            .suffix(" ×"),
                    );
                });
            }
        });
        if *self != previo
            && let Err(e) = self.componer()
        {
            *self = previo;
            ui.small(e);
        }
        ui.horizontal_wrapped(|ui| {
            ui.color_edit_button_srgb(&mut self.color);
            ui.small(if self.sintetico {
                "Grosor ajustado por contorno"
            } else if disponible.is_some_and(|f| f.rango_variable(self.cursiva).is_some()) {
                "Grosor variable"
            } else {
                "Grosor de la fuente"
            });
        });
        if self.excede {
            ui.small("La tinta sale de la caja. Reduce el tamaño o el espaciado.");
        }
        if self.faltan {
            ui.small("La familia elegida no cubre todos los caracteres.");
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::creativo::escena::{Capa, Contenido, Escena};

    #[test]
    fn texto_editable_peso_fraccionario_y_curvas_sin_instalacion() {
        let mut t = Texto::linea("Órbita / 42", "", 400., 66., [28, 32, 40], 560., 112.).unwrap();
        assert!(!t.svg().is_empty());
        let original = t.d.clone();
        t.cambiar_grosor(405.25).unwrap();
        assert_ne!(original, t.d);
        let letra = t.d.clone();
        t.espaciado = 1.75;
        t.componer().unwrap();
        assert_ne!(letra, t.d);
        let capa = Capa::nueva("Título", Contenido::Texto(t), 560., 112., 560, 112);
        let antes = Escena::desde(capa);
        let pixels = antes.render(1.).unwrap();
        assert!(pixels.rgba.chunks_exact(4).any(|p| p[3] != 0));
        let svg = antes.svg().unwrap();
        assert!(svg.contains("<path"));
        assert!(!svg.contains("<text"));
        let mut despues: Escena =
            serde_json::from_slice(&serde_json::to_vec(&antes).unwrap()).unwrap();
        let Contenido::Texto(t) = &mut despues.capas[0].arte else {
            panic!("Falta el texto")
        };
        assert_eq!(t.contenido(), "Órbita / 42");
        assert_eq!(t.grosor, 405.25);
        t.familia = "Familia que falta al importar".into();
        assert!(t.cambiar_grosor(500.).is_err());
        assert_eq!(t.grosor, 405.25);
        assert_eq!(despues.render(1.).unwrap(), pixels);
        assert_eq!(despues.svg().unwrap(), svg);
    }

    #[test]
    fn la_caja_de_entrada_conserva_la_linea_entera() {
        let t = Texto::linea("Ligaduras y acentos", "", 400., 32., [0; 3], 150., 24.).unwrap();
        assert!(t.tamano < 32.);
        assert!(!t.excede);
        assert!(!t.svg().is_empty());
    }

    #[test]
    fn rechaza_curvas_alteradas_y_grosor_invalido() {
        let mut t = Texto::nueva(720, 480);
        let anterior = t.clone();
        assert!(t.cambiar_grosor(f64::NAN).is_err());
        assert_eq!(t, anterior);
        t.d = Arc::new(String::from("M1 0\"/><text/>"));
        assert!(!t.validar());
        assert!(t.svg().is_empty());
    }

    #[cfg(windows)]
    #[test]
    fn curvas_en_fuente_local_de_windows() {
        let f = catalogo()
            .familias
            .iter()
            .find(|f| {
                f.instalada()
                    && ["Arial", "Segoe UI", "Times New Roman"].contains(&f.nombre_original())
            })
            .expect("Faltan las fuentes del sistema");
        let mut t =
            Texto::linea("ABC\nXYZ", &f.nombre, 400., 33., [12, 31, 42], 280., 130.).unwrap();
        assert_eq!(t.familia, f.nombre);
        assert!(!t.excede);
        let primera = t.svg();
        t.cambiar_grosor(402.).unwrap();
        assert_ne!(primera, t.svg());
        t.cambiar_grosor(400.).unwrap();
        assert_eq!(primera, t.svg());
        t.cambiar_grosor(701.).unwrap();
        let mut escena = Escena::nueva(280, 130);
        escena.capas.push(Capa::nueva(
            "Instalada",
            Contenido::Texto(t),
            280.,
            130.,
            280,
            130,
        ));
        escena.validar().unwrap();
        assert!(escena.svg().unwrap().contains("<path"));
    }
}
