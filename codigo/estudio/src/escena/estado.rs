//! Persistencia del Estudio. Las copias comparten objetos por índice en vez de repetir
//! todos los nodos por cada acción. Las cachés de dibujo se calculan al final.
use super::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashSet};

const VERSION: u8 = 1;
const MAX_BYTES: usize = 512 * 1024 * 1024;
const MAX_REFERENCIAS: usize = 32_000_000;

#[derive(Serialize, Deserialize)]
struct Foto {
    piezas: Vec<usize>,
    cajas: Vec<usize>,
    tr: HashMap<String, T>,
    pend: Vec<(String, Vec<usize>)>,
    n_fondo: u64,
    doc: Option<ed::Documento>,
}

#[derive(Serialize, Deserialize)]
struct Estado<E> {
    version: u8,
    escena: E,
    tr: HashMap<String, T>,
    sel: Vec<Ref>,
    tx: Option<Escribiendo>,
    copiado: Vec<(Option<(Pieza, T)>, Option<Caja>)>,
    piezas: Vec<Arc<Pieza>>,
    cajas: Vec<Arc<Caja>>,
    inicio: Foto,
    confirmada: Option<Foto>,
    arrastre: Option<Foto>,
    hist: Vec<Foto>,
    fut: Vec<Foto>,
}

// Durante la escritura cada Arc vive al menos tanto como el índice. En el archivo
// sólo se guardan enteros consecutivos, nunca direcciones de memoria.
fn indices<A>(
    lista: &[Arc<A>],
    tabla: &mut Vec<Arc<A>>,
    ids: &mut HashMap<*const A, usize>,
) -> Vec<usize> {
    lista
        .iter()
        .map(|v| {
            *ids.entry(Arc::as_ptr(v)).or_insert_with(|| {
                tabla.push(v.clone());
                tabla.len() - 1
            })
        })
        .collect()
}

fn recuperar<A>(indices: Vec<usize>, tabla: &[Arc<A>]) -> Result<Vec<Arc<A>>, String> {
    if indices.len() > tabla.len() {
        return Err("Historial inconsistente".into());
    }
    let mut vistos = HashSet::with_capacity(indices.len());
    indices
        .into_iter()
        .map(|i| {
            tabla
                .get(i)
                .filter(|_| vistos.insert(i))
                .cloned()
                .ok_or_else(|| "Referencia inválida o repetida en el historial".into())
        })
        .collect()
}

fn valida(t: &T) -> bool {
    [t.dx, t.dy, t.sx, t.sy, t.rot]
        .iter()
        .all(|v| v.abs() <= 100_000_000.)
        && t.sx != 0.
        && t.sy != 0.
}

impl Foto {
    fn copia(self, p: &[Arc<Pieza>], c: &[Arc<Caja>]) -> Result<Copia, String> {
        if !self.tr.values().all(valida)
            || self.n_fondo > u64::MAX / 2
            || self
                .pend
                .iter()
                .flat_map(|t| &t.1)
                .any(|&i| i >= self.piezas.len())
        {
            return Err("Transformación o fondo inválido en el historial".into());
        }
        if let Some(doc) = &self.doc {
            doc.validar_estado()?;
        }
        Ok(Copia {
            piezas: recuperar(self.piezas, p)?,
            cajas: recuperar(self.cajas, c)?,
            tr: self.tr,
            pend: self.pend,
            n_fondo: self.n_fondo,
            doc: self.doc,
        })
    }
}

struct Salida(Vec<u8>);
impl std::io::Write for Salida {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        if b.len() > MAX_BYTES - self.0.len() {
            return Err(std::io::Error::other(
                "El estado del Estudio supera 512 MiB",
            ));
        }
        self.0.extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Estudio {
    pub fn fuentes_referenciadas(&self) -> Vec<String> {
        let mut nombres = BTreeSet::new();
        let mut agregar = |c: &Caja| {
            nombres.insert(c.font.clone());
            if let Some(nombre) = c.familia_perfil() {
                nombres.insert(nombre.to_owned());
            }
        };
        for c in &self.sc.cajas {
            agregar(c);
        }
        for (_, c) in &self.copiado {
            if let Some(c) = c {
                agregar(c);
            }
        }
        let mut vistos = HashSet::new();
        for f in self
            .inicio
            .iter()
            .chain(&self.confirmada)
            .chain(&self.arrastre)
            .chain(&self.hist)
            .chain(&self.fut)
        {
            for c in &f.cajas {
                if vistos.insert(Arc::as_ptr(c)) {
                    agregar(c);
                }
            }
        }
        nombres.into_iter().collect()
    }

    pub fn guardar_estado(&self) -> Result<Vec<u8>, String> {
        let inicio = self.inicio.as_ref().ok_or("Falta la escena inicial")?;
        let n: usize = self
            .inicio
            .iter()
            .chain(&self.confirmada)
            .chain(&self.arrastre)
            .chain(&self.hist)
            .chain(&self.fut)
            .map(|f| f.piezas.len() + f.cajas.len())
            .sum();
        if n > MAX_REFERENCIAS {
            return Err("El historial es demasiado grande para el proyecto".into());
        }
        let (mut piezas, mut cajas) = (Vec::new(), Vec::new());
        let (mut ip, mut ic) = (HashMap::new(), HashMap::new());
        let mut foto = |c: &Copia| Foto {
            piezas: indices(&c.piezas, &mut piezas, &mut ip),
            cajas: indices(&c.cajas, &mut cajas, &mut ic),
            tr: c.tr.clone(),
            pend: c.pend.clone(),
            n_fondo: c.n_fondo,
            doc: c.doc.clone(),
        };
        let archivo = Estado {
            version: VERSION,
            escena: &self.sc,
            tr: self.tr.clone(),
            sel: self.sel.clone(),
            tx: self.tx.clone(),
            copiado: self.copiado.clone(),
            inicio: foto(inicio),
            confirmada: self.confirmada.as_ref().map(&mut foto),
            arrastre: self.arrastre.as_ref().map(&mut foto),
            hist: self.hist.iter().map(&mut foto).collect(),
            fut: self.fut.iter().map(&mut foto).collect(),
            piezas,
            cajas,
        };
        let mut datos = Salida(Vec::new());
        serde_json::to_writer(&mut datos, &archivo)
            .map_err(|e| format!("No se pudo guardar el Estudio. {e}"))?;
        Ok(datos.0)
    }

    pub fn abrir_estado(
        datos: &[u8],
        original: Arc<Vec<u8>>,
        cat: Option<Arc<dyn Fuentes>>,
        w: usize,
        h: usize,
    ) -> Result<Estudio, String> {
        if datos.len() > MAX_BYTES
            || w.checked_mul(h).and_then(|n| n.checked_mul(4)) != Some(original.len())
        {
            return Err("El tamaño del Estudio o de su original es inválido".into());
        }
        let mut a: Estado<EscenaDoc> = serde_json::from_slice(datos)
            .map_err(|e| format!("No se pudo leer el Estudio. {e}"))?;
        if a.version != VERSION {
            return Err("Versión de Estudio incompatible".into());
        }
        let n: usize = std::iter::once(&a.inicio)
            .chain(&a.confirmada)
            .chain(&a.arrastre)
            .chain(&a.hist)
            .chain(&a.fut)
            .map(|f| f.piezas.len() + f.cajas.len())
            .sum();
        if n > MAX_REFERENCIAS
            || a.hist.len() + a.fut.len() > 200
            || !a.tr.values().all(valida)
            || a.sel.iter().any(|r| match *r {
                Ref::P(i) => i >= a.escena.piezas.len(),
                Ref::C(i) => i >= a.escena.cajas.len(),
            })
            || a.tx
                .as_ref()
                .is_some_and(|t| t.i >= a.escena.cajas.len() || t.cursor > t.texto.len())
        {
            return Err("Historial, selección o cursor de Estudio inválidos".into());
        }
        let fuentes = cat.as_deref().map(Fuentes::cat);
        let mut perfiles = ed::Perfiles::default();
        a.escena
            .validar_con_perfiles(w, h, fuentes, &mut perfiles)?;
        for p in &a.piezas {
            p.validar_estado(w, h)?;
        }
        for c in &mut a.cajas {
            Arc::get_mut(c)
                .ok_or("Caja de historial compartida antes de validarla")?
                .validar_estado(fuentes, &mut perfiles)?;
        }
        for (p, c) in &mut a.copiado {
            match (p, c) {
                (Some((p, t)), None) if valida(t) => p.validar_estado(w, h)?,
                (None, Some(c)) => c.validar_estado(fuentes, &mut perfiles)?,
                _ => return Err("Portapapeles de Estudio inválido".into()),
            }
        }
        let copia = |f: Foto| f.copia(&a.piezas, &a.cajas);
        let inicio = copia(a.inicio)?;
        let confirmada = a.confirmada.map(copia).transpose()?;
        let arrastre = a.arrastre.map(copia).transpose()?;
        let hist = a.hist.into_iter().map(copia).collect::<Result<_, _>>()?;
        let fut = a.fut.into_iter().map(copia).collect::<Result<_, _>>()?;
        let mut e = Self::sin_pintar(a.escena, original, cat);
        e.tr = a.tr;
        e.sel = a.sel;
        e.tx = a.tx;
        e.copiado = a.copiado;
        e.inicio = Some(inicio);
        e.confirmada = confirmada;
        e.hist = hist;
        e.fut = fut;
        // Al reabrir ya no hay un puntero pulsado. La posición guardada sigue siendo
        // exacta y Deshacer vuelve al inicio de ese desplazamiento en una sola acción.
        if let Some(antes) = arrastre {
            e.registrar(antes);
        }
        e.repintar_todo();
        Ok(e)
    }
}
