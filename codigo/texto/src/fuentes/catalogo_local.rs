//! Catálogo de contornos locales. El origen se conserva para distinguir
//! versiones instaladas, archivos del documento y familias del paquete.
use super::{
    Arc, Catalogo, Familia, Font, HashMap, OnceLock, PathBuf, carpetas_sistema, pesos::Pesos,
};
use read_fonts::{TableProvider, types::NameId};
use std::collections::{BTreeMap, HashSet};

struct Registro {
    archivo: PathBuf,
    indice: u32,
    familia: String,
    alias: String,
    peso: u16,
    cursiva: bool,
    variable: bool,
    incrustable: bool,
}

fn leer(archivo: PathBuf, salida: &mut Vec<Registro>) {
    let Ok(b) = std::fs::read(&archivo) else {
        return;
    };
    let n = if b.starts_with(b"ttcf") && b.len() >= 12 {
        u32::from_be_bytes(b[8..12].try_into().unwrap()).min(4096)
    } else {
        1
    };
    let datos: Arc<dyn AsRef<[u8]> + Send + Sync> = Arc::new(b);
    for indice in 0..n {
        let Some(font) = Font::new(datos.clone(), indice) else {
            continue;
        };
        let nombre = |id: NameId| {
            font.names()
                .get(id)
                .and_then(|x| x.english_or_first())
                .map(|v| v.name().chars().collect::<String>().trim().to_owned())
                .filter(|v| !v.is_empty())
        };
        // El nombre WWS distingue, por ejemplo, Sitka Text y Sitka Banner
        // aunque ambas tengan el mismo peso en la misma colección TTC.
        let alias = nombre(NameId::FAMILY_NAME);
        let Some(familia) = nombre(NameId::WWS_FAMILY_NAME)
            .or_else(|| nombre(NameId::TYPOGRAPHIC_FAMILY_NAME))
            .or_else(|| alias.clone())
        else {
            continue;
        };
        let a = font.default_attributes();
        salida.push(Registro {
            archivo: archivo.clone(),
            indice,
            alias: alias.unwrap_or_else(|| familia.clone()),
            familia,
            peso: a.weight.value().round().clamp(1., 1000.) as u16,
            cursiva: !matches!(a.style, read_fonts::model::attribute::Style::Normal),
            variable: font
                .axes()
                .get_by_tag(harfrust::Tag::new(b"wght"))
                .is_some(),
            incrustable: font
                .tables()
                .os2()
                .is_ok_and(|o| o.fs_type() & (0x0002 | 0x0004 | 0x0200) == 0),
        });
    }
}

impl Familia {
    /// Nombre WWS de una cara para resolver las variantes ópticas de una colección.
    pub fn nombre_wws(datos: &[u8], indice: u32) -> Option<String> {
        let cara = read_fonts::FontRef::from_index(datos, indice).ok()?;
        let tabla = cara.name().ok()?;
        let registro = tabla.name_record().iter()
            .filter(|r| r.name_id() == NameId::WWS_FAMILY_NAME && r.is_unicode())
            .min_by_key(|r| r.language_id() != 0x409)?;
        let s = registro.string(tabla.string_data()).ok()?.chars().collect::<String>();
        let s = s.trim();
        (!s.is_empty() && s.len() < 256).then(|| s.to_owned())
    }

    pub fn nombre_original(&self) -> &str {
        self.nombre_original.as_deref().unwrap_or(&self.nombre)
    }
    pub fn instalada(&self) -> bool {
        self.src == 's' && self.licencia == "sistema"
    }
}

impl Catalogo {
    pub fn sistema() -> Vec<Arc<Familia>> {
        #[cfg(windows)]
        let archivos = super::instaladas::archivos();
        #[cfg(not(windows))]
        let archivos = vec![];
        Self::locales(&carpetas_sistema(), archivos)
    }
    pub fn de_carpetas(dirs: &[PathBuf]) -> Vec<Arc<Familia>> {
        Self::locales(dirs, Vec::new())
    }
    fn locales(dirs: &[PathBuf], mut archivos: Vec<PathBuf>) -> Vec<Arc<Familia>> {
        let mut pila = dirs.to_vec();
        let mut vistos = HashSet::new();
        while let Some(d) = pila.pop() {
            let Ok(real) = d.canonicalize() else { continue };
            if !vistos.insert(real) {
                continue;
            }
            let Ok(entradas) = std::fs::read_dir(d) else {
                continue;
            };
            for e in entradas.flatten() {
                let Ok(tipo) = e.file_type() else { continue };
                let p = e.path();
                if tipo.is_dir() {
                    pila.push(p);
                    continue;
                }
                let ext = p
                    .extension()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_ascii_lowercase();
                if tipo.is_file() && matches!(ext.as_str(), "ttf" | "otf" | "ttc" | "otc") {
                    archivos.push(p);
                }
            }
        }
        archivos.sort();
        archivos.dedup();
        let mut caras = Vec::new();
        for p in archivos {
            leer(p, &mut caras);
        }
        // Algunas fuentes declaran el mismo peso que otra cara de su familia
        // (Candara Light y Candara Regular). Separamos esos nombres en vez de
        // conservar solo el primer archivo que devuelva el sistema.
        let mut grupos: BTreeMap<_, HashSet<_>> = BTreeMap::new();
        for r in &caras {
            grupos
                .entry((r.familia.clone(), r.peso, r.cursiva))
                .or_default()
                .insert(r.alias.clone());
        }
        let mut familias: BTreeMap<String, Vec<Registro>> = BTreeMap::new();
        for r in caras {
            let clave = (r.familia.clone(), r.peso, r.cursiva);
            let nombre = if grupos[&clave].len() > 1 {
                &r.alias
            } else {
                &r.familia
            };
            familias.entry(nombre.clone()).or_default().push(r);
        }
        familias
            .into_iter()
            .map(|(nombre, registros)| {
                let mut f = Familia {
                    nombre,
                    nombre_original: None,
                    nombres_estilo: vec![],
                    pesos_finos: Pesos::default(),
                    pesos: vec![],
                    pesos_it: vec![],
                    src: 's',
                    cat: String::new(),
                    licencia: "sistema".into(),
                    archivos: HashMap::new(),
                    archivos_it: HashMap::new(),
                    caras: HashMap::new(),
                    caras_it: HashMap::new(),
                    crudos: None,
                    indice: HashMap::new(),
                    incrustable: true,
                };
                for r in registros {
                    if r.variable {
                        f.pesos_finos
                            .registrar(r.cursiva, r.archivo.clone(), r.indice);
                    }
                    let (archivos, caras, pesos) = if r.cursiva {
                        (&mut f.archivos_it, &mut f.caras_it, &mut f.pesos_it)
                    } else {
                        (&mut f.archivos, &mut f.caras, &mut f.pesos)
                    };
                    if archivos.contains_key(&r.peso) {
                        continue;
                    }
                    archivos.insert(r.peso, vec![(r.archivo, "")]);
                    caras.insert(r.peso, OnceLock::new());
                    pesos.push(r.peso);
                    if r.indice > 0 {
                        f.indice.insert((r.peso, r.cursiva), r.indice);
                    }
                    f.incrustable &= r.incrustable;
                    if r.alias != f.nombre {
                        f.nombres_estilo.push((r.alias, r.peso, r.cursiva));
                    }
                }
                f.pesos.sort_unstable();
                f.pesos_it.sort_unstable();
                Arc::new(f)
            })
            .collect()
    }
    pub fn con_sistema(mut self) -> Self {
        self.agregar_locales(Self::sistema());
        self
    }
    /// Conserva ambas versiones si comparten el nombre, sin cambiar la
    /// referencia de una caja existente ni duplicar archivos ya incorporados.
    pub fn agregar_locales(&mut self, nuevas: Vec<Arc<Familia>>) -> usize {
        let inicio = self.familias.len();
        let mut nombres: HashSet<_> = self
            .familias
            .iter()
            .map(|f| f.nombre.to_lowercase())
            .collect();
        for mut f in nuevas {
            if !nombres.insert(f.nombre.to_lowercase()) {
                if self.familias.iter().any(|v| {
                    v.nombre_original() == f.nombre_original()
                        && v.licencia == f.licencia
                        && v.archivos == f.archivos
                        && v.archivos_it == f.archivos_it
                        && v.indice == f.indice
                }) {
                    continue;
                }
                let origen = if f.instalada() { "Sistema" } else { "Carpeta" };
                let base = format!("{} · {origen}", f.nombre);
                let mut clave = base.clone();
                let mut n = 2;
                while !nombres.insert(clave.to_lowercase()) {
                    clave = format!("{base} {n}");
                    n += 1;
                }
                let Some(v) = Arc::get_mut(&mut f) else {
                    continue;
                };
                v.nombre_original = Some(std::mem::replace(&mut v.nombre, clave));
            }
            self.familias.push(f);
        }
        self.familias.len() - inicio
    }
}
