//! Descriptores para el índice privado del equipo. Las rutas sólo se admiten desde
//! ese índice. El proyecto transporta las huellas de los recursos que necesita.
use super::{Familia, OnceLock, PathBuf};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
pub struct FichaLocal {
    pub nombre: String,
    original: Option<String>,
    estilos: Vec<(String, u16, bool)>,
    // Peso, cursiva, índice dentro de la colección y archivo.
    caras: Vec<(u16, bool, u32, PathBuf)>,
    variables: [Option<(PathBuf, u32)>; 2],
}

impl Familia {
    pub fn ficha_local(&self) -> Option<FichaLocal> {
        if self.src != 's' {
            return None;
        }
        let mut caras = Vec::new();
        for (it, pesos, archivos) in [
            (false, &self.pesos, &self.archivos),
            (true, &self.pesos_it, &self.archivos_it),
        ] {
            for &peso in pesos {
                let [(ruta, "")] = archivos.get(&peso)?.as_slice() else {
                    return None;
                };
                caras.push((
                    peso,
                    it,
                    self.indice.get(&(peso, it)).copied().unwrap_or(0),
                    ruta.clone(),
                ));
            }
        }
        Some(FichaLocal {
            nombre: self.nombre.clone(),
            original: self.nombre_original.clone(),
            estilos: self.nombres_estilo.clone(),
            caras,
            variables: self.pesos_finos.archivos.clone(),
        })
    }
}

impl FichaLocal {
    pub fn archivos(&self) -> impl Iterator<Item = (u16, bool, u32, &std::path::Path)> {
        self.caras
            .iter()
            .map(|(p, it, n, f)| (*p, *it, *n, f.as_path()))
            .chain(
                self.variables
                    .iter()
                    .enumerate()
                    .filter_map(|(i, v)| v.as_ref().map(|(f, n)| (0, i == 1, *n, f.as_path()))),
            )
    }

    /// Mantiene el alias que distinguía a una homónima y la exclusión de la
    /// incrustación de archivos privados al exportar el SVG.
    pub fn abrir_privada(self) -> Result<Familia, String> {
        if self.caras.is_empty()
            || self.caras.len() > 2000
            || self.nombre.is_empty()
            || self.archivos().any(|(_, _, n, f)| {
                n >= 4096
                    || !f.is_absolute()
                    || !matches!(
                        f.extension()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .to_ascii_lowercase()
                            .as_str(),
                        "ttf" | "otf" | "ttc" | "otc"
                    )
            })
        {
            return Err("Ficha de fuente local inválida".into());
        }
        let mut f = Familia {
            nombre: self.nombre,
            nombre_original: self.original,
            nombres_estilo: self.estilos,
            pesos: vec![],
            pesos_it: vec![],
            src: 's',
            cat: String::new(),
            licencia: "carpeta local".into(),
            archivos: Default::default(),
            archivos_it: Default::default(),
            caras: Default::default(),
            caras_it: Default::default(),
            crudos: None,
            indice: Default::default(),
            pesos_finos: Default::default(),
            incrustable: false,
        };
        f.pesos_finos.archivos = self.variables;
        for (peso, it, n, ruta) in self.caras {
            let (pesos, caras, archivos) = if it {
                (&mut f.pesos_it, &mut f.caras_it, &mut f.archivos_it)
            } else {
                (&mut f.pesos, &mut f.caras, &mut f.archivos)
            };
            if !(1..=1000).contains(&peso) || caras.insert(peso, OnceLock::new()).is_some() {
                return Err("Peso de fuente local inválido".into());
            }
            pesos.push(peso);
            archivos.insert(peso, vec![(ruta, "")]);
            if n > 0 {
                f.indice.insert((peso, it), n);
            }
        }
        Ok(f)
    }
}
