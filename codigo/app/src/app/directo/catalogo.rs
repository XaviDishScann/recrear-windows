//! Sustituye solo el texto enlazado en la copia nativa de cada fila.
use super::*;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

#[derive(Default, Clone, Serialize, Deserialize)]
pub(super) struct Catalogo {
    pub(super) tabla: Option<Arc<trabajo::TablaLotes>>,
    pub(super) fila: usize,
    enlaces: BTreeMap<usize, Enlace>,
}
#[derive(Default, Clone, Serialize, Deserialize)]
struct Enlace {
    columna: usize,
    antes: String,
    despues: String,
}
impl Enlace {
    fn valor(&self, fila: &[String]) -> String {
        format!("{}{}{}", self.antes, fila[self.columna], self.despues)
    }
}

pub(super) fn comprobar(
    doc: &Documento,
    cambios: &Cambios,
) -> Result<(Vec<u8>, Documento), String> {
    let datos = doc
        .nativa
        .as_ref()
        .ok_or("Falta el documento nativo.")?
        .aplicar(cambios)?;
    let re = trabajo::abrir_bytes_nivel(&doc.nombre, &datos, doc.pagina, doc.muestreo)?;
    if (re.im.w, re.im.h, re.paginas, re.muestreo)
        != (doc.im.w, doc.im.h, doc.paginas, doc.muestreo)
    {
        return Err(
            "La copia cambió el tamaño, número de páginas o muestreo. No se guardó.".into(),
        );
    }
    Ok((datos, re))
}

// Aviso heurístico. Nunca se cambian ceros iniciales ni se sustituyen letras.
fn alerta(valor: &str) -> Option<&'static str> {
    if valor.trim().is_empty() {
        return Some("Campo vacío");
    }
    if valor.len() > 65536 || valor.chars().any(char::is_control) {
        return Some("Texto demasiado largo o con saltos de línea");
    }
    let dudoso = valor
        .split(|c: char| !c.is_alphanumeric() && c != '|')
        .any(|s| {
            let cuenta = s.chars().filter(char::is_ascii_digit).count();
            cuenta > 0
                && cuenta < s.chars().count()
                && s.chars()
                    .all(|c| c.is_ascii_digit() || "OoIl|BSZ".contains(c))
        });
    dudoso.then_some("Posible confusión OCR entre letra y número")
}

impl Catalogo {
    pub(super) fn vinculado(&self) -> bool {
        !self.enlaces.is_empty()
    }
    pub(super) fn cargar(&mut self, t: trabajo::TablaLotes) -> String {
        let anteriores = self.enlaces.len();
        self.enlaces.retain(|_, e| {
            let Some(nombre) = self.tabla.as_ref().and_then(|t| t.cols.get(e.columna)) else {
                return false;
            };
            let Some(i) = t.cols.iter().position(|c| c == nombre) else {
                return false;
            };
            e.columna = i;
            true
        });
        self.tabla = Some(Arc::new(t));
        self.fila = 0;
        if anteriores != self.enlaces.len() {
            format!(
                "Se quitaron {} enlaces sin columna equivalente. Revisa la tabla.",
                anteriores - self.enlaces.len()
            )
        } else {
            String::new()
        }
    }
    pub(super) fn validar(&self, objetos: &[Objeto]) -> Result<(), String> {
        let error = "Fila, columna o texto del catálogo incorrecto.";
        let Some(t) = &self.tabla else {
            return if self.fila == 0 && !self.vinculado() {
                Ok(())
            } else {
                Err(error.into())
            };
        };
        if t.cols.is_empty()
            || self.fila >= t.filas.len()
            || t.filas.iter().any(|r| r.len() != t.cols.len())
            || self.enlaces.iter().any(|(&i, e)| {
                objetos.get(i).is_none_or(|o| o.texto.is_none())
                    || e.columna >= t.cols.len()
                    || e.antes.len() > 65536
                    || e.despues.len() > 65536
            })
        {
            return Err(error.into());
        }
        Ok(())
    }
    pub(super) fn aplicar(&self, base: &Cambios, fila: usize) -> Cambios {
        let mut salida = base.clone();
        if let Some(t) = &self.tabla {
            for (&i, e) in &self.enlaces {
                salida.entry(i).or_default().texto = Some(e.valor(&t.filas[fila]));
            }
        }
        salida
    }
    fn exportar(
        &self,
        doc: &Documento,
        base: &Cambios,
        carpeta: &Path,
        zona: Option<Zona>,
    ) -> Result<String, String> {
        let t = self.tabla.as_ref().ok_or("Elige una tabla.")?;
        if !self.vinculado() {
            return Err("Vincula al menos un texto.".into());
        }
        let ext = doc
            .nativa
            .as_ref()
            .ok_or("Falta el documento nativo.")?
            .extension();
        let mut escritos = 0;
        let mut avisos = 0;
        let mut fallos = Vec::new();
        for (fila, valores) in t.filas.iter().enumerate() {
            let resultado = (|| {
                let cambios = self.aplicar(base, fila);
                let (datos, re) = comprobar(doc, &cambios)?;
                if let Some(z) = zona {
                    let caja = Zona::abarcar(&doc.im.rgba, &re.im.rgba, doc.im.w);
                    if !caja.is_some_and(|c| z.contiene(c)) {
                        return Err("No se pudo verificar un cambio dentro de la zona.".to_string());
                    }
                }
                let archivo = carpeta.join(format!("Copia-{:05}.{ext}", fila + 1));
                nativa::guardar_copia(&archivo, &datos)
            })();
            match resultado {
                Ok(()) => escritos += 1,
                Err(e) if fallos.len() < 8 => fallos.push(format!("Fila {} · {e}", fila + 1)),
                Err(_) => (),
            }
            avisos += usize::from(
                self.enlaces
                    .values()
                    .any(|e| alerta(&valores[e.columna]).is_some()),
            );
        }
        let mut resumen = format!(
            "{escritos} de {} copias guardadas. {avisos} {} con avisos de texto.",
            t.filas.len(),
            if avisos == 1 { "fila" } else { "filas" }
        );
        for e in fallos.iter().take(8) {
            resumen.push_str(&format!("\n{e}"));
        }
        let restantes = t.filas.len() - escritos - fallos.len();
        if restantes > 0 {
            resumen.push_str(&format!("\nY {restantes} fallos más."));
        }
        Ok(resumen)
    }
}

impl Editor {
    pub(super) fn invalidar_catalogo(&mut self) {
        self.vista = None;
        self.mostrar = 0;
        self.guardado = false;
    }
    pub(super) fn panel_catalogo(&mut self, ui: &mut egui::Ui) {
        let i = self.seleccion;
        let texto = self.objetos[i].texto.is_some();
        if !texto && self.catalogo.tabla.is_none() {
            return;
        }
        ui.strong("Catálogo de textos");
        if ui.button("Cargar CSV, Excel o JSON").clicked()
            && let Some(ruta) = rfd::FileDialog::new()
                .add_filter("Tabla", &["csv", "xlsx", "json"])
                .pick_file()
        {
            self.lanzar(move || trabajo::leer_datos(&ruta).map(Preparado::Tabla));
            return;
        }
        let Some(t) = self.catalogo.tabla.clone() else {
            return;
        };
        let mut editar = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("{} · {} filas", t.archivo, t.filas.len()));
            if ui.small_button("Quitar tabla").clicked() {
                self.catalogo = Catalogo::default();
                self.invalidar_catalogo();
            }
        });
        if self.catalogo.tabla.is_none() {
            return;
        }
        if texto {
            let anterior = self.catalogo.enlaces.get(&i).map(|e| e.columna);
            let mut col = anterior;
            egui::ComboBox::from_id_salt("columna_directa")
                .selected_text(anterior.map_or("Texto fijo", |c| t.cols[c].as_str()))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut col, None, "Texto fijo");
                    for (j, nombre) in t.cols.iter().enumerate() {
                        ui.selectable_value(&mut col, Some(j), nombre);
                    }
                });
            if col != anterior {
                editar = true;
                if let Some(c) = col {
                    self.catalogo.enlaces.entry(i).or_default().columna = c;
                } else {
                    self.catalogo.enlaces.remove(&i);
                }
            }
            if let Some(e) = self.catalogo.enlaces.get_mut(&i) {
                ui.weak(
                    "La columna reemplaza el texto fijo de este objeto y mantiene su posición.",
                );
                ui.horizontal(|ui| {
                    let w = (ui.available_width() * 0.45).max(42.);
                    editar |= ui
                        .add(
                            egui::TextEdit::singleline(&mut e.antes)
                                .desired_width(w)
                                .hint_text("Prefijo"),
                        )
                        .changed();
                    editar |= ui
                        .add(
                            egui::TextEdit::singleline(&mut e.despues)
                                .desired_width(w)
                                .hint_text("Sufijo"),
                        )
                        .changed();
                });
            }
        } else {
            ui.weak("Selecciona un texto para vincular otra columna.");
        }
        if !self.catalogo.vinculado() {
            if editar {
                self.invalidar_catalogo();
            }
            return;
        }
        let mut n = self.catalogo.fila + 1;
        ui.horizontal(|ui| {
            if ui.add_enabled(n > 1, egui::Button::new("‹")).clicked() {
                n -= 1;
            }
            ui.add(
                egui::DragValue::new(&mut n)
                    .range(1..=t.filas.len())
                    .prefix("Fila "),
            );
            ui.label(format!("de {}", t.filas.len()));
            if ui
                .add_enabled(n < t.filas.len(), egui::Button::new("›"))
                .clicked()
            {
                n += 1;
            }
        });
        if ui.small_button("Siguiente fila con aviso").clicked() {
            let buscar = (n..t.filas.len()).chain(0..n).find(|&j| {
                self.catalogo
                    .enlaces
                    .values()
                    .any(|e| alerta(&t.filas[j][e.columna]).is_some())
            });
            if let Some(j) = buscar {
                n = j + 1;
                self.aviso.clear();
            } else {
                self.aviso = "La revisión de columnas vinculadas no detectó avisos.".into();
            }
        }
        editar |= n - 1 != self.catalogo.fila;
        self.catalogo.fila = n - 1;
        if editar {
            self.invalidar_catalogo();
        }
        let fila = &t.filas[self.catalogo.fila];
        for (&id, e) in &self.catalogo.enlaces {
            ui.label(format!(
                "{} · {} → {}",
                self.objetos[id].id,
                t.cols[e.columna],
                e.valor(fila)
            ));
            if let Some(a) = alerta(&fila[e.columna]) {
                ui.colored_label(ui.visuals().warn_fg_color, a);
            }
        }
        if let Some(enlace) = self.catalogo.enlaces.get(&i) {
            let col = enlace.columna;
            let mut valor = fila[col].clone();
            ui.label(format!("Corregir «{}» en esta fila", t.cols[col]));
            if ui
                .push_id((i, n, col), |ui| ui.text_edit_singleline(&mut valor))
                .inner
                .on_hover_text(
                    "Solo cambia la tabla del proyecto. Se conserva el archivo de origen.",
                )
                .changed()
            {
                drop(t);
                let tabla = Arc::make_mut(self.catalogo.tabla.as_mut().unwrap());
                tabla.filas[n - 1][col] = valor;
                self.invalidar_catalogo();
                ui.ctx().request_repaint();
                return;
            }
        }
        let permite = !self.limitar || self.zona.is_some();
        let ext = self.doc.nativa.as_ref().unwrap().extension().to_uppercase();
        if ui.add_enabled(permite,egui::Button::new(format!("Exportar {} copias {ext}…",t.filas.len())))
            .on_hover_text("Genera una copia por fila en la carpeta elegida. Se conservan los archivos existentes.")
            .clicked() && let Some(dir)=rfd::FileDialog::new().pick_folder(){
            let catalogo=self.catalogo.clone();
            let doc=self.doc.clone();
            let cambios=self.cambios.clone();
            let zona=if self.limitar{self.zona}else{None};
            self.aviso="Generando copias y verificando páginas…".into();
            self.lanzar(move||catalogo.exportar(&doc,&cambios,&dir,zona).map(Preparado::Lote));
        }
        ui.separator();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn catalogo_pdf_csv_preserva_paginas_posiciones_y_archivos() -> Result<(), String> {
        let pdf = include_bytes!("../../../comprobar/documento.pdf");
        let d = Arc::new(trabajo::abrir_bytes_nivel("documento.pdf", pdf, 1, 1)?);
        let original = d.nativa.as_ref().unwrap();
        let mut e = Editor::base(d.clone());
        e.objetos = original.objetos()?;
        let i = e
            .objetos
            .iter()
            .position(|o| o.texto.as_deref() == Some("Pagina 2"))
            .unwrap();
        let otra = e
            .objetos
            .iter()
            .position(|o| o.texto.as_deref().is_some_and(|s| s.contains("Fecha")))
            .unwrap();
        let dir = std::env::temp_dir().join(format!(
            "Recrear-catalogo-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&dir).unwrap();
        let csv = dir.join("artículos.csv");
        std::fs::write(&csv, "Articulo,Color\nTaza,Azul\nPlato,Verde\n").unwrap();
        e.catalogo.cargar(trabajo::leer_datos(&csv)?);
        std::fs::remove_file(csv).unwrap();
        e.catalogo.enlaces.insert(
            i,
            Enlace {
                columna: 0,
                antes: "Modelo ".into(),
                despues: " A".into(),
            },
        );
        e.catalogo.fila = 1;
        e.cambiar(
            otra,
            Cambio {
                texto: Some("Texto fijo".into()),
                ..Default::default()
            },
        );
        let bytes = e.guardar_estado()?;
        drop(e);
        let r = Editor::abrir_estado(&bytes, d.clone())?;
        assert!(r.guardar_estado()? == bytes);
        let generar = |z| r.catalogo.exportar(&d, &r.cambios, &dir, z);
        assert!(generar(Some(Zona(0, 0, 1, 1)))?.starts_with("0 de 2"));
        assert!(generar(None)?.starts_with("2 de 2"));
        assert!(generar(None)?.starts_with("0 de 2"));
        for (n, esperado) in ["Modelo Taza A", "Modelo Plato A"].iter().enumerate() {
            let archivo = dir.join(format!("Copia-{:05}.pdf", n + 1));
            let salida = std::fs::read(&archivo).unwrap();
            let editado = nativa::Fuente::de("copia.pdf", &salida, 1)
                .unwrap()
                .objetos()?;
            assert_eq!(editado[i].texto.as_deref(), Some(*esperado));
            assert_eq!(editado[otra].texto.as_deref(), Some("Texto fijo"));
            let primera = |s: &[u8]| {
                nativa::Fuente::de("copia.pdf", s, 0)
                    .unwrap()
                    .objetos()
                    .unwrap()
            };
            assert_eq!(primera(&salida), primera(pdf));
            std::fs::remove_file(archivo).unwrap();
        }
        std::fs::remove_dir(dir).unwrap();
        assert!(alerta("2O26").is_some());
        assert!(alerta("1001").is_none());
        Ok(())
    }
}
