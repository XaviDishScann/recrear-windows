//! Cifras pequeñas ajustadas a la cuadrícula de píxeles. Compara el texto completo
//! con las caras del documento a tamaños enteros, sin suponer el alto de un «0».
//! El dibujo con hinting sirve solo para reconocer. Se conserva el texto vectorial.
use super::{Fam, Fila, Img, Prop, rayas};
use crate::fuentes::Cara;
use harfrust::font::{Kind, Source};
use rayon::prelude::*;
use skia_safe::{AlphaType, Color, ColorType, Font, FontHinting, FontMgr, ImageInfo, Paint, Point, Typeface, surfaces};
use std::sync::Arc;

// Un patrón aporta al voto y puede sustituir la métrica de una línea solo
// cuando su similitud coseno con la tinta es mayor que 0,80.
const UMBRAL: f32 = 0.20;

#[derive(Clone)]
struct Muestra {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
    tinta: Vec<f32>,
    energia: f32,
}

impl Muestra {
    fn de(src: &Img, q: &Prop) -> Option<Self> {
        if q.ang.abs() > 0.02 || q.h > 52.0 || q.w > 400.0 {
            return None;
        }
        let r = rayas(src, q)?;
        let (x, y) = ((q.cx + r.tinta.0).floor() as usize, (q.cy + r.banda.0).floor() as usize);
        let w = (r.tinta.1 - r.tinta.0).round() as usize;
        let h = (r.banda.1 - r.banda.0).round() as usize;
        if !(5..=36).contains(&h)
            || !(6..=400).contains(&w)
            || x.saturating_add(w) > src.w
            || y.saturating_add(h) > src.h
        {
            return None;
        }
        let mut tinta = Vec::with_capacity(w * h);
        for j in y..y + h {
            for i in x..x + w {
                let p = src.px(i, j);
                let l = 0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32;
                tinta.push(((l - r.papel) / (r.color - r.papel)).clamp(0.0, 1.0));
            }
        }
        let energia = tinta.iter().map(|v| v * v).sum::<f32>();
        (energia > 4.0).then_some(Self {
            x,
            y,
            w,
            h,
            tinta,
            energia,
        })
    }

    // Distancia coseno en la misma ventana para todos los candidatos. El contraste
    // varía con el suavizado. La tinta fuera del recorte también penaliza.
    fn distancia(&self, alfa: &[u8], paso: usize, inicio: usize, masa: f32) -> f32 {
        let mut producto = 0.0;
        for (a, b) in self.tinta.chunks_exact(self.w).zip(alfa[inicio..].chunks(paso)) {
            producto += a.iter().zip(b).map(|(&x, &y)| x * y as f32).sum::<f32>();
        }
        (1.0 - producto / (255.0 * (self.energia * masa).sqrt())).max(0.0)
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Encaje {
    pub x: f64,
    pub y: f64,
    pub size: f64,
    error: f32,
}

pub(super) struct Modelo {
    pub indice: usize,
    pub cara: Arc<Cara>,
    trozo: usize,
    tipo: Typeface,
}

impl Modelo {
    fn nuevo(gestor: &FontMgr, indice: usize, cara: Arc<Cara>) -> Option<Self> {
        let trozo = cara.componer("0", false).glifos.first()?.trozo as usize;
        let f = &cara.trozos.get(trozo)?.font;
        let (Source::Blob(bytes), Kind::Sfnt(_, n)) = (f.source(), f.kind()) else {
            return None;
        };
        if n > i32::MAX as u32 {
            return None;
        }
        let tipo = gestor.new_from_data(skia_safe::Data::new_copy(bytes), n)?;
        Some(Self {
            indice,
            cara,
            trozo,
            tipo,
        })
    }

    fn medir(&self, m: &Muestra, texto: &str) -> Option<Encaje> {
        if texto.chars().count() > 40 {
            return None;
        }
        let comp = self.cara.componer(texto, false);
        if comp
            .glifos
            .iter()
            .any(|g| g.trozo as usize != self.trozo || g.gid == 0 || g.gid > u16::MAX as u32)
        {
            return None;
        }
        let caja = self.cara.trazo(texto, 1.0, 0.0, 0.0, 0.0).compute_tight_bounds();
        if caja.width() < 0.3 || caja.height() < 0.3 {
            return None;
        }
        let centro = (m.w as f32 / caja.width()).round();
        if !(5.0..=49.0).contains(&centro) {
            return None;
        }
        const M: usize = 5;
        let (w, h) = (m.w + 2 * M, m.h + 2 * M);
        let info = ImageInfo::new((w as i32, h as i32), ColorType::Alpha8, AlphaType::Premul, None);
        let mut superficie = surfaces::raster(&info, None, None)?;
        let mut alfa = vec![0; w * h];
        let glifos: Vec<u16> = comp.glifos.iter().map(|g| g.gid as u16).collect();
        let mut mejor: Option<Encaje> = None;
        // En el lienzo alfa, gris medio evita la corrección de contraste que
        // Skia aplica a la cobertura de las letras muy claras u oscuras.
        let mut pintura = Paint::default();
        pintura.set_color(Color::GRAY);
        for cuerpo in [centro, centro - 1.0, centro + 1.0] {
            if !(6.0..=48.0).contains(&cuerpo)
                || (caja.height() * cuerpo - m.h as f32).abs() > 3.0
                || (caja.width() * cuerpo - m.w as f32).abs() > 3.0
            {
                continue;
            }
            let mut fuente = Font::new(self.tipo.clone(), cuerpo);
            let (x, y) = (
                M as f32 - (caja.left() * cuerpo).round(),
                M as f32 - (caja.top() * cuerpo).round(),
            );
            // La composición acumula avances fraccionarios. Al redondear
            // glifo a glifo, un origen distinto desplaza algunas cifras 1 px.
            for dx in [0.0, -1.0 / 3.0, 1.0 / 3.0] {
                let posiciones: Vec<_> = comp
                    .glifos
                    .iter()
                    .map(|g| Point::new((g.x * cuerpo + dx).round(), (g.y * cuerpo).round()))
                    .collect();
                for ajuste in [FontHinting::Normal, FontHinting::Slight] {
                    fuente
                        .set_subpixel(false)
                        .set_hinting(ajuste)
                        .set_edging(skia_safe::font::Edging::AntiAlias);
                    let lienzo = superficie.canvas();
                    lienzo.clear(Color::TRANSPARENT);
                    lienzo.draw_glyphs_at(&glifos, posiciones.as_slice(), (x, y), &fuente, &pintura);
                    if !superficie.read_pixels(&info, &mut alfa, w, (0, 0)) {
                        continue;
                    }
                    let masa = alfa.iter().map(|&a| (a as f32 / 255.0).powi(2)).sum::<f32>();
                    if masa == 0.0 {
                        continue;
                    }
                    for j in M - 1..=M + 1 {
                        for i in M - 1..=M + 1 {
                            let error = m.distancia(&alfa, w, j * w + i, masa);
                            if mejor.is_none_or(|a| error < a.error) {
                                mejor = Some(Encaje {
                                    x: m.x as f64 + x as f64 - i as f64 + dx as f64,
                                    y: m.y as f64 + y as f64 - j as f64,
                                    size: cuerpo as f64,
                                    error,
                                });
                            }
                        }
                    }
                }
            }
        }
        mejor
    }

    pub(super) fn contorno(
        &self,
        src: &Img,
        f: &crate::ocr::Fuente,
        texto: &str,
        a: Encaje,
    ) -> Option<crate::afinar::Afinado> {
        // El contorno sin hinting se coloca al subpíxel. Se conserva el cuerpo reconocido
        // y el avance natural para que al editar otra cifra siga cabiendo en la celda.
        let medir = |x, y, vueltas| {
            crate::afinar::linea_lim(
                src, &self.cara, texto, a.size, 0.0, 0.0, x, y, 0.0, &f.fill, &f.bg, 0.20, 0.08, vueltas,
            )
        };
        let inicial = medir(a.x, a.y, 0)?;
        let desplazado = medir(a.x, a.y, 80)
            .filter(|r| (r.x - a.x).abs() <= 1.0 && (r.y - a.y).abs() <= 1.0)
            .and_then(|r| medir(r.x, r.y, 0))
            .filter(|r| r.err < inicial.err);
        Some(desplazado.unwrap_or(inicial))
    }

    pub(super) fn encaje(&self, src: &Img, fila: &Fila) -> Option<Encaje> {
        let m = Muestra::de(src, &fila.p)?;
        self.medir(&m, &fila.f.as_ref()?.text).filter(|a| a.error < UMBRAL)
    }
}

// Una lectura errónea no debe decidir la familia. Cada línea aporta solo cuando
// encaja y el voto se reparte entre familia y peso, sin favorecer el trazo fino.
pub(super) fn elegir(src: &Img, filas: &[Fila], indices: &[usize], candidatas: &[Fam]) -> Option<Modelo> {
    let muestras: Vec<_> = indices
        .iter()
        .filter_map(|&i| {
            let f = filas[i].f.as_ref()?;
            Some((Muestra::de(src, &filas[i].p)?, f.text.as_str()))
        })
        .collect();
    votar(&muestras, filas, candidatas)
}

fn votar(muestras: &[(Muestra, &str)], filas: &[Fila], candidatas: &[Fam]) -> Option<Modelo> {
    if muestras.len() < 2 {
        return None;
    }
    let gestor = FontMgr::new();
    let mut modelos = vec![];
    for (i, fam) in candidatas.iter().enumerate() {
        let mut previo = None;
        for meta in [400, 700] {
            let Some(&peso) = fam.f.pesos.iter().min_by_key(|&&p| p.abs_diff(meta)) else {
                continue;
            };
            if previo == Some(peso) {
                continue;
            }
            previo = Some(peso);
            if let Some(m) = fam.f.cara(peso).and_then(|c| Modelo::nuevo(&gestor, i, c)) {
                modelos.push(m);
            }
        }
    }
    let notas: Vec<_> = modelos
        .par_iter()
        .map(|modelo| {
            muestras
                .iter()
                .filter_map(|(m, t)| modelo.medir(m, t))
                .map(|a| (1.0 - a.error / UMBRAL).max(0.0))
                .sum::<f32>()
        })
        .collect();
    let mejor = notas.iter().copied().reduce(f32::max)?;
    // Una sola coincidencia perfecta vale 1. El umbral requiere evidencias
    // de al menos dos líneas y aumenta con el tamaño de la muestra.
    let minimo = (muestras.len() as f32 * 0.35).max(1.1);
    if mejor < minimo {
        return None;
    }
    // En cifras idénticas o casi idénticas, desempata el texto largo del
    // documento. No se prioriza una familia del catálogo por su nombre.
    let apoyo = |k: usize| {
        filas
            .iter()
            .filter_map(|r| r.f.as_ref())
            .filter(|f| f.fam.nombre == modelos[k].cara.fam)
            .map(|f| f.text.chars().filter(|c| c.is_alphabetic()).count())
            .filter(|&n| n >= 8)
            .sum::<usize>()
    };
    let k = (0..notas.len())
        .filter(|&k| notas[k] >= (mejor * 0.99).max(minimo))
        .max_by(|&a, &b| apoyo(a).cmp(&apoyo(b)).then_with(|| notas[a].total_cmp(&notas[b])))?;
    let mejor = notas[k];
    if std::env::var_os("RECREAR_DEPURA_CORTO").is_some() {
        eprintln!(
            "  cuadrícula: {} {} ({mejor:.2} de {})",
            modelos[k].cara.fam,
            modelos[k].cara.wt,
            muestras.len()
        );
    }

    Some(modelos.swap_remove(k))
}

// Una tabla puede tener referencias en negrita e importes en otra familia.
// Se agrupa por la tinta real de cada línea, sin exigir ancho uniforme. Las
// coordenadas se comparan con la primera fila para que la columna no derive.
fn grupo(ms: &[(usize, Muestra)], usados: &[bool], k: usize) -> Vec<usize> {
    let m = &ms[k].1;
    (0..3)
        .map(|lado| {
            let eje = |a: &Muestra| [a.x, a.x + a.w / 2, a.x + a.w][lado];
            let mut grupo = vec![k];
            let mut fin = m.y + m.h;
            for j in k + 1..ms.len() {
                let n = &ms[j].1;
                if n.y > fin + 5 * m.h {
                    break;
                }
                if !usados[j] && n.y >= fin && m.h.abs_diff(n.h) <= 3 && eje(m).abs_diff(eje(n)) <= (m.h / 2).max(3) {
                    grupo.push(j);
                    fin = n.y + n.h;
                }
            }
            grupo
        })
        .max_by_key(Vec::len)
        .unwrap()
}

fn sin_bordes(t: &str) -> &str {
    t.trim_matches(['|', ']', '[', '¦'])
        .trim()
        .trim_end_matches(['.', ','])
        .trim()
}

// Es solo una hipótesis para reconocer la fuente. Para aceptar cualquier
// cambio se vuelven a comparar por separado los píxeles de cada alternativa.
fn plantilla(t: &str, signo: Option<char>) -> String {
    let s = sin_bordes(t)
        .replace(['–', '—'], "-")
        .replace(", ", ",")
        .replace(". ", ".");
    match signo {
        Some(c) if s.ends_with(c) || s.ends_with(|d: char| d.is_ascii_digit()) => {
            format!("{} {c}", s.trim_end_matches(c).trim_end())
        }
        _ => s,
    }
}

fn opciones(texto: &str, signo: Option<char>, decimales: &[usize]) -> Vec<String> {
    let t = sin_bordes(texto);
    let mut o = vec![texto.to_owned(), t.to_owned(), plantilla(texto, signo)];
    if t.contains(' ') {
        o.push(t.replace(' ', ""));
    }
    if let Some(c) = signo.filter(|&c| t.ends_with(c) || t.ends_with(|d: char| d.is_ascii_digit())) {
        let b = t.trim_end_matches(c).trim_end();
        o.push(format!("{b}{c}"));
        // Un porcentaje a veces se leyó como dos signos, con un dígito
        // aislado entre el importe y el %. Nunca se recorta un dígito unido.
        if c == '%' && t.ends_with(c) {
            if let Some((a, resto)) = b.rsplit_once(' ') {
                if resto.len() == 1
                    && resto.as_bytes()[0].is_ascii_digit()
                    && a.rsplit_once(['.', ','])
                        .is_some_and(|(_, cola)| cola.len() >= 2 && cola.bytes().all(|d| d.is_ascii_digit()))
                {
                    o.push(format!("{a} {c}"));
                    o.push(format!("{a}{c}"));
                }
            }
        }
    }
    if t.bytes().all(|d| d.is_ascii_digit()) {
        for &d in decimales {
            if t.len() > d {
                let (a, b) = t.split_at(t.len() - d);
                for c in ['.', ','] {
                    o.push(format!("{a}{c}{b}"));
                }
            }
        }
    }
    for (i, c) in t.char_indices() {
        if matches!(c, '.' | ',') {
            let mut v = t.to_owned();
            v.replace_range(i..i + 1, if c == ',' { "." } else { "," });
            o.push(v);
        }
    }
    o.sort();
    o.dedup();
    o
}

fn lectura(
    modelo: &Modelo,
    m: &Muestra,
    t: &str,
    signo: Option<char>,
    decimales: &[usize],
) -> Option<(String, Encaje)> {
    let mut a: Vec<_> = opciones(t, signo, decimales)
        .into_iter()
        .filter_map(|s| modelo.medir(m, &s).map(|e| (s, e)))
        .collect();
    a.sort_by(|a, b| a.1.error.total_cmp(&b.1.error));
    let (mejor, e) = a.first()?;
    if e.error >= 0.13 {
        return None;
    }
    let original = a.iter().find(|(s, _)| s == t);
    if mejor != t {
        let pierde_digito = super::ndig(mejor) != super::ndig(t);
        let mejora = original.map_or(1.0, |(_, q)| q.error) - e.error;
        let margen = a.get(1).map_or(1.0, |(_, q)| q.error) - e.error;
        let seguro = if pierde_digito {
            e.error < 0.05 && mejora > 0.20 && margen > 0.10
        } else {
            e.error < 0.11 && mejora > 0.01 && margen > 0.005
        };
        if !seguro {
            return original.filter(|(_, q)| q.error < 0.13).cloned();
        }
    }
    Some((mejor.clone(), *e))
}

fn aplicar(src: &Img, modelo: &Modelo, fam: &Fam, r: &mut Fila, texto: String, a: Encaje, log: &mut super::DocLog) {
    let Some(f) = r.f.as_mut() else { return };
    if f.text == texto
        && f.nombre() == modelo.cara.fam
        && f.wt == modelo.cara.wt
        && !f.it
        && (f.size - a.size).abs() < 0.01
    {
        return;
    }
    // El editor dibuja sin hinting. Se verifica también el contorno
    // vectorial contra el ajuste anterior, como en fuente_de_lo_corto.
    let Some(e0) = crate::afinar::error_tal_cual(src, f) else {
        return;
    };
    let Some(ajuste) = modelo.contorno(src, f, &texto, a) else {
        return;
    };
    if ajuste.err > 3.0 * e0 {
        return;
    }
    if texto != f.text {
        log.var_log.push(format!("{} → {} (columna)", f.text, texto));
        r.read_text.get_or_insert_with(|| f.text.clone());
        r.variant = Some("columna".into());
        r.text = texto.clone();
        f.text = texto;
    }
    f.fam = fam.f.clone();
    f.src = fam.f.src;
    f.wt = modelo.cara.wt;
    f.it = false;
    f.x = ajuste.x;
    f.y = ajuste.y;
    f.size = a.size;
    f.ang = 0.;
    f.esc = 1.;
    f.sp = 0.;
    f.ws = 0.;
    if let Some(c) = crate::afinar::color_texto(src, &modelo.cara, f) {
        f.fill = c;
    }
}

pub(super) fn columnas(src: &Img, filas: &mut [Fila], todas: &[Fam], log: &mut super::DocLog) {
    if [
        "RECREAR_SIN_COLUMNAS_CIFRAS",
        "RECREAR_SIN_CORTO",
        "RECREAR_SIN_CUADRICULA",
    ]
    .iter()
    .any(|n| std::env::var_os(n).is_some())
    {
        return;
    }
    let mut ms: Vec<_> = filas
        .iter()
        .enumerate()
        .filter_map(|(i, r)| {
            let t = &r.f.as_ref()?.text;
            if super::ndig(t) < 2 || t.chars().filter(|d| d.is_alphabetic()).count() > 1 || t.chars().count() > 20 {
                return None;
            }
            let mut p = r.p.clone();
            // Un grado de error en una caja estrecha cambia el muestreo de la
            // última cifra. Solo se endereza si la deriva total es subpíxel.
            if p.ang.abs() <= 0.035 && p.w * p.ang.abs() <= 1.0 {
                p.ang = 0.;
            }
            let m = Muestra::de(src, &p)?;
            (m.h <= 19).then_some((i, m))
        })
        .collect();
    if ms.len() < 3 {
        return;
    }
    ms.sort_by_key(|(_, m)| m.y);
    let mut usados = vec![false; ms.len()];
    // Hasta ocho muestras por columna para el voto. Se limita ese coste
    // por página, sin limitar las filas que puede verificar el ganador.
    let mut presupuesto = 120;
    // Con catálogos muy grandes se reutiliza la preselección de la etapa
    // anterior y las familias de documento, incluidas las fuentes del SO.
    let candidatas: Vec<_> = todas
        .iter()
        .filter(|fam| {
            todas.len() <= 512
                || super::COMUNES.contains(&fam.f.nombre.as_str())
                || filas
                    .iter()
                    .filter_map(|r| r.f.as_ref())
                    .any(|f| f.nombre() == fam.f.nombre || f.cand.iter().any(|c| c.0 == fam.f.nombre))
        })
        .cloned()
        .collect();
    for k in 0..ms.len() {
        if usados[k] {
            continue;
        }
        let indices = grupo(&ms, &usados, k);
        if indices.len() < 3 {
            continue;
        }
        let n = indices.len().min(8);
        if presupuesto < n {
            break;
        }
        presupuesto -= n;
        for &j in &indices {
            usados[j] = true;
        }
        let textos: Vec<_> = indices
            .iter()
            .map(|&j| filas[ms[j].0].f.as_ref().unwrap().text.as_str())
            .collect();
        let signo = ['%', '€', '£', '$']
            .into_iter()
            .find(|&c| textos.iter().filter(|t| t.ends_with(c)).count() * 2 > textos.len());
        let decimales: Vec<_> = (1..=3)
            .filter(|&d| {
                textos
                    .iter()
                    .filter(|t| {
                        t.rsplit_once(['.', ','])
                            .is_some_and(|(_, cola)| cola.len() == d && cola.bytes().all(|b| b.is_ascii_digit()))
                    })
                    .count()
                    >= 2
            })
            .collect();
        let votos: Vec<_> = textos.iter().take(n).map(|t| plantilla(t, signo)).collect();
        let muestra: Vec<_> = indices
            .iter()
            .zip(&votos)
            .map(|(&j, t)| (ms[j].1.clone(), t.as_str()))
            .collect();
        let Some(modelo) = votar(&muestra, filas, &candidatas) else {
            continue;
        };
        for j in indices {
            let (i, m) = &ms[j];
            let f = filas[*i].f.as_ref().unwrap();
            if let Some((texto, a)) = lectura(&modelo, m, &f.text, signo, &decimales) {
                aplicar(src, &modelo, &candidatas[modelo.indice], &mut filas[*i], texto, a, log);
            }
        }
    }
}
