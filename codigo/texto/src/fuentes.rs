//! Las fuentes: se cargan del archivo (woff2, ttf u otf), se componen con HarfRust (el HarfBuzz de Rust)
//! y se dibujan con sus contornos exactos, sin pasar por el sistema (ni DirectWrite ni fontconfig), así que el
//! mismo texto sale igual en cualquier PC.
use harfrust::font::glyph::outline::{DrawMemory, DrawOptions, PathSink};
use harfrust::font::Font;
use harfrust::{Buffer, Direction, Feature, GlyphId, ShapeOptions, ShaperFont};
use skia_safe::{Path, PathBuilder};
use std::collections::HashMap;
use std::path::{Path as FsPath, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// Los rangos de Unicode de los dos trozos de Google Fonts que se usan (los mismos que la app web).
pub const LATIN: &str = "U+0000-00FF, U+0131, U+0152-0153, U+02BB-02BC, U+02C6, U+02DA, U+02DC, U+0304, U+0308, U+0329, U+2000-206F, U+20AC, U+2122, U+2191, U+2193, U+2212, U+2215, U+FEFF, U+FFFD";
pub const LATIN_EXT: &str = "U+0100-02BA, U+02BD-02C5, U+02C7-02CC, U+02CE-02D7, U+02DD-02FF, U+0304, U+0308, U+0329, U+1D00-1DBF, U+1E00-1E9F, U+1EF2-1EFF, U+2020, U+20A0-20AB, U+20AD-20C0, U+2113, U+2C60-2C7F, U+A720-A7FF";

pub fn rangos(s: &str) -> Vec<(u32, u32)> {
    s.split(',').filter_map(|t| {
        let t = t.trim().trim_start_matches("U+").trim_start_matches("u+");
        let mut it = t.split('-');
        let a = u32::from_str_radix(it.next()?, 16).ok()?;
        let b = it.next().map(|b| u32::from_str_radix(b, 16).ok()).unwrap_or(Some(a))?;
        Some((a, b))
    }).collect()
}

/// Un trozo de una fuente (por ejemplo el latino de Inter 700) con su rango.
pub struct Trozo { pub rango: Vec<(u32, u32)>, pub font: Font, upem: f32, contornos: Mutex<HashMap<u32, Arc<Vec<Orden>>>>,
    /// los bytes de la fuente (los mismos que lee `font`) y su índice en la colección: para el dibujo ajustado a los
    /// píxeles (skrifa)
    pub(crate) datos: Arc<Vec<u8>>,
    /// la cara dentro de su archivo (.ttc); 0 en un archivo de una sola cara (para el PDF, que la vuelve a cargar)
    pub indice: u32,
    /// el ajuste a los píxeles de cada cuerpo (en 1/64 de px) y los contornos ajustados de cada glifo a cada cuerpo
    hint: Mutex<HashMap<u32, Option<Arc<skrifa::outline::HintingInstance>>>>, contornos_hint: Mutex<HashMap<(u32, u32), Arc<Vec<Orden>>>> }

/// Una orden de un contorno en unidades de la fuente (y hacia abajo); se guarda así para poder compartirla entre hilos.
#[derive(Clone, Copy)]
pub enum Orden { M(f32, f32), L(f32, f32), Q(f32, f32, f32, f32), C(f32, f32, f32, f32, f32, f32), Z }

impl Trozo {
    pub fn de_bytes(bytes: &[u8], rango: Vec<(u32, u32)>) -> Option<Trozo> { Trozo::de_bytes_n(bytes, rango, 0) }
    /// Como de_bytes, con la cara `n` de una colección (.ttc).
    pub fn de_bytes_n(bytes: &[u8], rango: Vec<(u32, u32)>, n: u32) -> Option<Trozo> {
        let datos = if bytes.starts_with(b"wOF2") { wuff::decompress_woff2(bytes).ok()? } else if bytes.starts_with(b"wOFF") { wuff::decompress_woff1(bytes).ok()? } else { bytes.to_vec() };
        let datos = Arc::new(datos);
        let font = Font::new(datos.clone() as Arc<dyn AsRef<[u8]> + Send + Sync>, n)?;
        let upem = font.units_per_em() as f32;
        Some(Trozo { rango, font, upem, contornos: Mutex::new(HashMap::new()), datos, indice: n, hint: Mutex::new(HashMap::new()), contornos_hint: Mutex::new(HashMap::new()) })
    }
    pub fn cubre(&self, c: u32) -> bool { self.rango.is_empty() || self.rango.iter().any(|&(a, b)| c >= a && c <= b) }
    pub fn tiene(&self, c: u32) -> bool { self.font.charmap().map_unicode(c).is_some() }
    pub fn upem(&self) -> f32 { self.upem }
    /// El contorno de un glifo en unidades de la fuente, con la y hacia abajo.
    pub fn contorno(&self, g: u32) -> Arc<Vec<Orden>> {
        if let Some(p) = self.contornos.lock().unwrap().get(&g) { return p.clone(); }
        let mut s = Sumidero { v: Vec::new() };
        if let Some(o) = self.font.outline_glyphs().get(GlyphId::new(g)) { let _ = o.draw(&DrawOptions::new(), DrawMemory::Scratch, &mut s); }
        let p = Arc::new(s.v);
        self.contornos.lock().unwrap().insert(g, p.clone());
        p
    }
    /// El contorno de un glifo ajustado a los píxeles a `ppem` px por em (como el texto pequeño de una captura, un PDF
    /// rasterizado o Windows: troncos y alturas encajados en la rejilla), en píxeles y con la y hacia abajo. skrifa con
    /// su motor por defecto (las instrucciones de la fuente si las trae, si no el autoajuste) y destino suave normal: el
    /// mismo resultado en cualquier PC. None si la fuente no se deja (entonces se dibuja sin ajustar).
    pub fn contorno_hint(&self, g: u32, ppem: f64) -> Option<Arc<Vec<Orden>>> {
        use skrifa::MetadataProvider;
        let k = (ppem * 64.0).round() as u32;
        if let Some(p) = self.contornos_hint.lock().unwrap().get(&(g, k)) { return Some(p.clone()); }
        let fr = skrifa::FontRef::from_index(self.datos.as_slice(), self.indice).ok()?;
        let og = fr.outline_glyphs();
        let inst = {
            let mut h = self.hint.lock().unwrap();
            if h.len() > 48 { h.clear(); }
            h.entry(k).or_insert_with(|| skrifa::outline::HintingInstance::new(&og, skrifa::instance::Size::new(k as f32 / 64.0), skrifa::instance::LocationRef::default(),
                skrifa::outline::HintingOptions::default()).ok().map(Arc::new)).clone()?
        };
        let gl = og.get(skrifa::GlyphId::new(g))?;
        let mut s = Sumidero { v: Vec::new() };
        gl.draw(skrifa::outline::DrawSettings::hinted(&inst, false), &mut s).ok()?;
        let p = Arc::new(s.v);
        let mut c = self.contornos_hint.lock().unwrap();
        if c.len() > 20000 { c.clear(); }
        c.insert((g, k), p.clone());
        Some(p)
    }
}

/// (el mismo trazador sirve para skrifa: su OutlinePen es el PathSink de read-fonts)
struct Sumidero { v: Vec<Orden> }
impl PathSink for Sumidero {
    fn move_to(&mut self, x: f32, y: f32) { self.v.push(Orden::M(x, -y)); }
    fn line_to(&mut self, x: f32, y: f32) { self.v.push(Orden::L(x, -y)); }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) { self.v.push(Orden::Q(cx, -cy, x, -y)); }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) { self.v.push(Orden::C(a, -b, c, -d, x, -y)); }
    fn close(&mut self) { self.v.push(Orden::Z); }
}

/// Una cara: una familia en un grosor, hecha de trozos (como los @font-face con unicode-range de la web).
/// `esc`: escala horizontal (1 = la fuente tal cual). Nativo: un PDF puede estrechar o ensanchar una fuente (el Tz: el
/// BOE pone el nombre del ministerio en Arimo al 62,5 % y algunas tablas al 85 %), como la escala horizontal de
/// Photoshop. La cara escalada comparte los trozos y escala los avances y los contornos a lo ancho; el espaciado entre
/// letras y palabras va aparte, en píxeles de la imagen.
pub struct Cara { pub fam: String, pub wt: u16, pub trozos: Arc<Vec<Trozo>>, formas: Mutex<HashMap<(String, bool), Arc<Corrida>>>, pub esc: f64,
    escaladas: Mutex<Vec<(i64, Arc<Cara>)>> }

/// Un glifo ya colocado, en unidades de la fuente salvo `ch`, que es el índice del carácter (para el espaciado).
#[derive(Clone, Copy, Debug)]
pub struct Glifo { pub trozo: u16, pub gid: u32, pub x: f32, pub y: f32, pub ch: u32 }

/// El texto compuesto en una cara: los glifos y lo que avanza, a 1 px de tamaño (se escala al dibujar).
#[derive(Debug)]
pub struct Corrida { pub glifos: Vec<Glifo>, pub avance: f32, pub nch: u32 }

impl Cara {
    pub fn nueva(fam: &str, wt: u16, trozos: Vec<Trozo>) -> Cara { Cara { fam: fam.to_string(), wt, trozos: Arc::new(trozos), formas: Mutex::new(HashMap::new()), esc: 1.0, escaladas: Mutex::new(vec![]) } }
    /// La misma cara con escala horizontal `k` (sobre la fuente tal cual: 1 = sin escala). Se guarda: dibujar o medir
    /// varias veces con la misma escala no vuelve a componer el texto.
    pub fn escalada(self: &Arc<Cara>, k: f64) -> Arc<Cara> {
        if !k.is_finite() || k <= 0.0 || (k - self.esc).abs() < 5e-4 { return self.clone(); }
        let clave = (k * 1e4).round() as i64;
        let mut v = self.escaladas.lock().unwrap();
        if let Some((_, c)) = v.iter().find(|(q, _)| *q == clave) { return c.clone(); }
        let c = Arc::new(Cara { fam: self.fam.clone(), wt: self.wt, trozos: self.trozos.clone(), formas: Mutex::new(HashMap::new()), esc: clave as f64 / 1e4, escaladas: Mutex::new(vec![]) });
        if v.len() > 64 { v.remove(0); }
        v.push((clave, c.clone())); c
    }
    /// Qué trozo pinta cada carácter: el primero cuyo rango lo cubre y que tiene el glifo.
    fn trozo_de(&self, c: u32) -> usize {
        self.trozos.iter().position(|t| t.cubre(c) && t.tiene(c)).or_else(|| self.trozos.iter().position(|t| t.tiene(c))).unwrap_or(0)
    }
    /// Compone el texto (con su interletraje) a 1 px. Con espaciado entre letras, sin ligaduras (como Chrome).
    pub fn componer(&self, texto: &str, sin_lig: bool) -> Arc<Corrida> {
        let k = (texto.to_string(), sin_lig);
        if let Some(c) = self.formas.lock().unwrap().get(&k) { return c.clone(); }
        let chars: Vec<char> = texto.chars().collect();
        let mut glifos = Vec::new();
        let mut pen = 0f32;
        let mut i = 0;
        let feats: Vec<Feature> = if sin_lig { ["liga=0", "clig=0"].iter().filter_map(|s| s.parse().ok()).collect() } else { vec![] };
        while i < chars.len() {
            let t = self.trozo_de(chars[i] as u32);
            let mut j = i + 1;
            while j < chars.len() && self.trozo_de(chars[j] as u32) == t { j += 1; }
            let tz = &self.trozos[t];
            let s: String = chars[i..j].iter().collect();
            // los índices de bytes de cada carácter, para pasar del grupo de HarfRust al índice del carácter
            let offs: Vec<usize> = s.char_indices().map(|(b, _)| b).collect();
            let mut buf = Buffer::new();
            buf.push_str(&s);
            buf.set_direction(Direction::LeftToRight);
            buf.guess_segment_properties();
            let sf = ShaperFont::new(&tz.font);
            let _ = harfrust::shape(&sf, &mut buf, ShapeOptions::new().features(&feats));
            let k1 = 1.0 / tz.upem; let kx = k1 * self.esc as f32;
            for (gi, gp) in buf.glyph_infos().iter().zip(buf.glyph_positions()) {
                let ch = i as u32 + offs.partition_point(|&b| b <= gi.cluster as usize).saturating_sub(1) as u32;
                glifos.push(Glifo { trozo: t as u16, gid: gi.glyph_id, x: pen + gp.x_offset as f32 * kx, y: -(gp.y_offset as f32) * k1, ch });
                pen += gp.x_advance as f32 * kx;
            }
            i = j;
        }
        let c = Arc::new(Corrida { glifos, avance: pen, nch: chars.len() as u32 });
        self.formas.lock().unwrap().insert(k, c.clone());
        c
    }
    /// fontBoundingBoxAscent y fontBoundingBoxDescent en em (los de la fuente de la «H»): la línea de OS/2 si la fuente
    /// pide USE_TYPO_METRICS, si no la de hhea (como Skia con FreeType). Sin ninguna, 0,8 y 0,2 (lo que usa la web).
    /// ¿Tiene esta cara una letra propia para el carácter `c`?
    pub fn tiene(&self, c: u32) -> bool { self.trozos.iter().any(|t| t.tiene(c)) }
    pub fn lineas(&self) -> (f64, f64) {
        let tz = &self.trozos[self.trozo_de('H' as u32)];
        let m = tz.font.metrics();
        match m.h_line() { Some(l) => { let u = m.units_per_em as f64; (l.ascender.to_f64() / u, -l.descender.to_f64() / u) } None => (0.8, 0.2) }
    }
    /// measureText(text).width a ese tamaño y espaciado.
    pub fn ancho(&self, texto: &str, size: f64, sp: f64) -> f64 {
        let c = self.componer(texto, sp.abs() > 1e-9);
        c.avance as f64 * size + sp * c.nch as f64
    }
    /// El contorno de un glifo, con su origen en (gx, gy), añadido al trazo.
    fn poner(&self, pb: &mut PathBuilder, g: &Glifo, size: f64, gx: f32, gy: f32) {
        let tz = &self.trozos[g.trozo as usize];
        let p = tz.contorno(g.gid);
        let s = size as f32 / tz.upem; let sx = s * self.esc as f32;
        let t = |x: f32, y: f32| (gx + x * sx, gy + y * s);
        for o in p.iter() { match *o {
            Orden::M(a, b) => { pb.move_to(t(a, b)); }
            Orden::L(a, b) => { pb.line_to(t(a, b)); }
            Orden::Q(a, b, c, d) => { pb.quad_to(t(a, b), t(c, d)); }
            Orden::C(a, b, c, d, e, f) => { pb.cubic_to(t(a, b), t(c, d), t(e, f)); }
            Orden::Z => { pb.close(); }
        } }
    }
    /// Como trazo, con espaciado entre palabras (wordSpacing): ws más tras cada espacio.
    pub fn trazo_ws(&self, texto: &str, size: f64, sp: f64, ws: f64, x: f64, y: f64) -> Path {
        if ws.abs() < 1e-12 { return self.trazo(texto, size, sp, x, y); }
        let c = self.componer(texto, sp.abs() > 1e-9);
        let chars: Vec<char> = texto.chars().collect();
        let mut nsp = vec![0usize; chars.len() + 1];
        for (i, ch) in chars.iter().enumerate() { nsp[i + 1] = nsp[i] + (*ch == ' ') as usize; }
        let mut pb = PathBuilder::new();
        for g in &c.glifos {
            let gx = (x + g.x as f64 * size + sp * g.ch as f64 + ws * nsp[(g.ch as usize).min(chars.len())] as f64) as f32;
            self.poner(&mut pb, g, size, gx, (y + g.y as f64 * size) as f32);
        }
        pb.detach()
    }
    /// La línea (origen en 0, 0) sin el carácter `i`, y dónde empieza y acaba ese carácter en ella (su avance, sin el
    /// espaciado de después): para probar otra letra en su sitio sin mover las demás. None si el carácter no tiene un
    /// glifo propio (va dentro de una ligadura).
    pub fn trazo_sin(&self, texto: &str, size: f64, sp: f64, ws: f64, i: usize) -> Option<(Path, f64, f64)> {
        let c = self.componer(texto, sp.abs() > 1e-9);
        if c.glifos.iter().filter(|g| g.ch as usize == i).count() != 1 { return None; }
        self.trazo_sin_tramo(texto, size, sp, ws, i, i + 1)
    }
    /// Como trazo_sin, sin los caracteres de `a` a `b` (sin incluir b): una palabra entera, para probarla con otra cara.
    pub fn trazo_sin_tramo(&self, texto: &str, size: f64, sp: f64, ws: f64, a: usize, b: usize) -> Option<(Path, f64, f64)> {
        let c = self.componer(texto, sp.abs() > 1e-9);
        let chars: Vec<char> = texto.chars().collect();
        if a >= b || b > chars.len() { return None; }
        let mut nsp = vec![0usize; chars.len() + 1];
        for (k, ch) in chars.iter().enumerate() { nsp[k + 1] = nsp[k] + (*ch == ' ') as usize; }
        let pen = |g: &Glifo| g.x as f64 * size + sp * g.ch as f64 + ws * nsp[(g.ch as usize).min(chars.len())] as f64;
        let xa = pen(c.glifos.iter().find(|g| g.ch as usize == a)?);
        let xb = match c.glifos.iter().find(|g| g.ch as usize >= b) {
            Some(g) => { if g.ch as usize != b { return None; } pen(g) - sp - ws * (nsp[b] - nsp[b - 1]) as f64 }
            None => c.avance as f64 * size + sp * (b - 1) as f64 + ws * nsp[b - 1] as f64,
        };
        let mut pb = PathBuilder::new();
        for g in c.glifos.iter().filter(|g| (g.ch as usize) < a || g.ch as usize >= b) { self.poner(&mut pb, g, size, pen(g) as f32, (g.y as f64 * size) as f32); }
        Some((pb.detach(), xa, xb))
    }
    /// Como trazo_ws, con cada glifo ajustado a los píxeles a `size` px por em (Trozo::contorno_hint): solo para
    /// comparar con la tinta el texto pequeño (doc::fuente_de_lo_corto); la página y lo exportado se dibujan con trazo.
    /// Los glifos van donde los pone la composición sin ajustar (origen continuo); la escala horizontal no se ajusta. Un
    /// glifo que la fuente no deja ajustar se dibuja sin ajustar.
    pub fn trazo_hint(&self, texto: &str, size: f64, sp: f64, ws: f64, x: f64, y: f64) -> Path {
        let c = self.componer(texto, sp.abs() > 1e-9);
        let chars: Vec<char> = texto.chars().collect();
        let mut nsp = vec![0usize; chars.len() + 1];
        for (i, ch) in chars.iter().enumerate() { nsp[i + 1] = nsp[i] + (*ch == ' ') as usize; }
        let mut pb = PathBuilder::new();
        for g in &c.glifos {
            let gx = (x + g.x as f64 * size + sp * g.ch as f64 + ws * nsp[(g.ch as usize).min(chars.len())] as f64) as f32;
            let gy = (y + g.y as f64 * size) as f32;
            match self.trozos[g.trozo as usize].contorno_hint(g.gid, size) {
                Some(p) if (self.esc - 1.0).abs() < 1e-9 => {
                    let t = |a: f32, b: f32| (gx + a, gy + b);
                    for o in p.iter() { match *o {
                        Orden::M(a, b) => { pb.move_to(t(a, b)); }
                        Orden::L(a, b) => { pb.line_to(t(a, b)); }
                        Orden::Q(a, b, c, d) => { pb.quad_to(t(a, b), t(c, d)); }
                        Orden::C(a, b, c, d, e, f) => { pb.cubic_to(t(a, b), t(c, d), t(e, f)); }
                        Orden::Z => { pb.close(); }
                    } }
                }
                _ => self.poner(&mut pb, g, size, gx, gy),
            }
        }
        pb.detach()
    }
    /// El contorno del texto con su línea base en (x, y), como fillText con letterSpacing.
    pub fn trazo(&self, texto: &str, size: f64, sp: f64, x: f64, y: f64) -> Path {
        let c = self.componer(texto, sp.abs() > 1e-9);
        let mut pb = PathBuilder::new();
        for g in &c.glifos { self.poner(&mut pb, g, size, (x + g.x as f64 * size + sp * g.ch as f64) as f32, (y + g.y as f64 * size) as f32); }
        pb.detach()
    }
}

/// Una familia del catálogo: sus grosores y dónde están sus archivos.
pub struct Familia { pub nombre: String, pub pesos: Vec<u16>, pub src: char, pub cat: String, pub licencia: String, archivos: HashMap<u16, Vec<(PathBuf, &'static str)>>, caras: HashMap<u16, OnceLock<Option<Arc<Cara>>>>,
    /// las cursivas (los -italic.woff2 del paquete), por grosor
    pub pesos_it: Vec<u16>, archivos_it: HashMap<u16, Vec<(PathBuf, &'static str)>>, caras_it: HashMap<u16, OnceLock<Option<Arc<Cara>>>>,
    /// los bytes de una familia de una sola cara (la incrustada de un PDF o una fuente del usuario), para incrustarla al exportar
    crudos: Option<Vec<u8>>,
    /// fuentes del sistema: la cara de cada (grosor, cursiva) dentro de su archivo (.ttc), y si su licencia deja
    /// incrustarla al exportar (OS/2 fsType sin «licencia restringida»); si no, el SVG la nombra sin incrustarla
    indice: HashMap<(u16, bool), u32>, pub incrustable: bool }

impl Familia {
    /// Una familia de una sola cara, de los bytes de la fuente (TrueType u OpenType): la fuente incrustada de un PDF
    /// («Familia (PDF)», como la registra la app web) o una fuente del usuario. src 'u'.
    pub fn de_bytes(nombre: &str, wt: u16, it: bool, bytes: &[u8]) -> Option<Familia> {
        let tz = Trozo::de_bytes(bytes, vec![])?;
        let cell = OnceLock::new(); let _ = cell.set(Some(Arc::new(Cara::nueva(nombre, wt, vec![tz]))));
        let (mut caras, mut caras_it) = (HashMap::new(), HashMap::new());
        if it { caras_it.insert(wt, cell); } else { caras.insert(wt, cell); }
        Some(Familia { nombre: nombre.to_string(), pesos: if it { vec![] } else { vec![wt] }, src: 'u', cat: String::new(), licencia: String::new(), archivos: HashMap::new(), caras,
            pesos_it: if it { vec![wt] } else { vec![] }, archivos_it: HashMap::new(), caras_it, crudos: Some(bytes.to_vec()), indice: HashMap::new(), incrustable: true })
    }
    /// La cara más cercana a ese grosor y estilo: la cursiva si se pide y la hay; si no, la normal; y una familia solo cursiva, la suya.
    pub fn cara_cerca(&self, wt: u16, it: bool) -> Option<Arc<Cara>> {
        let cerca = |ps: &Vec<u16>, it: bool| { let mut p = ps.clone(); p.sort_by_key(|w| (*w as i32 - wt as i32).abs()); p.into_iter().find_map(|w| self.cara_estilo(w, it)) };
        if it && !self.pesos_it.is_empty() { if let Some(c) = cerca(&self.pesos_it, true) { return Some(c); } }
        cerca(&self.pesos, false).or_else(|| cerca(&self.pesos_it, true))
    }
    pub fn cara(&self, wt: u16) -> Option<Arc<Cara>> { self.cara_estilo(wt, false) }
    /// Los archivos de la cara más cercana a ese grosor y estilo, tal cual (woff2, ttf u otf), con el rango de Unicode que
    /// cubre cada uno (vacío: todo): para incrustarlos en un SVG con @font-face. Devuelve también el grosor y el estilo usados.
    pub fn archivos_cara(&self, wt: u16, it: bool) -> Option<(u16, bool, Vec<(Vec<u8>, &'static str)>)> {
        if let Some(b) = &self.crudos { let (w, i) = if !self.pesos.is_empty() { (self.pesos[0], false) } else { (self.pesos_it[0], true) }; return Some((w, i, vec![(b.clone(), "")])); }
        if self.src == 's' && (!self.incrustable || !self.indice.is_empty()) { return None; }
        let usar_it = it && !self.archivos_it.is_empty();
        let arch = if usar_it { &self.archivos_it } else { &self.archivos };
        let mut ws: Vec<u16> = arch.keys().copied().collect(); ws.sort_by_key(|w| ((*w as i32 - wt as i32).abs(), *w));
        let w = *ws.first()?;
        let v: Vec<(Vec<u8>, &'static str)> = arch.get(&w)?.iter().filter_map(|(f, s)| std::fs::read(f).ok().map(|b| (b, if s.is_empty() { "" } else if *s == "latin" { LATIN } else { LATIN_EXT }))).collect();
        Some((w, usar_it, v))
    }
    /// Los bytes (TrueType u OpenType, ya sin comprimir) del trozo latino de la cara más cercana: para dibujar con ella un
    /// PDF que pide una fuente estándar sin incrustarla (Helvetica → Arimo…). La cursiva si se pide y la hay.
    pub fn sfnt_latin(&self, wt: u16, it: bool) -> Option<Vec<u8>> {
        let arch = if it && !self.archivos_it.is_empty() { &self.archivos_it } else { &self.archivos };
        let mut ws: Vec<u16> = arch.keys().copied().collect(); ws.sort_by_key(|w| ((*w as i32 - wt as i32).abs(), *w));
        let (f, _) = arch.get(ws.first()?)?.iter().find(|(_, s)| *s == "latin")?;
        let b = std::fs::read(f).ok()?;
        if b.starts_with(b"wOF2") { wuff::decompress_woff2(&b).ok() } else if b.starts_with(b"wOFF") { wuff::decompress_woff1(&b).ok() } else { Some(b) }
    }
    /// La cara de ese grosor, normal o cursiva.
    pub fn cara_estilo(&self, wt: u16, it: bool) -> Option<Arc<Cara>> {
        let (caras, archivos) = if it { (&self.caras_it, &self.archivos_it) } else { (&self.caras, &self.archivos) };
        let cell = caras.get(&wt)?;
        cell.get_or_init(|| {
            let mut tz = Vec::new();
            for (f, sub) in archivos.get(&wt)? {
                let b = std::fs::read(f).ok()?;
                if sub.is_empty() { tz.push(Trozo::de_bytes_n(&b, vec![], self.indice.get(&(wt, it)).copied().unwrap_or(0))?); }
                else { tz.push(Trozo::de_bytes(&b, rangos(if *sub == "latin" { LATIN } else { LATIN_EXT }))?); }
            }
            if tz.is_empty() { None } else { Some(Arc::new(Cara::nueva(&self.nombre, wt, tz))) }
        }).clone()
    }
}

/// El catálogo de Google Fonts que lleva la app (los paquetes @fontsource: latin y latin-ext, estilo normal).
pub struct Catalogo { pub familias: Vec<Arc<Familia>> }

impl Catalogo {
    pub fn cargar(dir: &FsPath) -> Catalogo {
        let mut familias = Vec::new();
        let mut ds: Vec<_> = std::fs::read_dir(dir).map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).collect()).unwrap_or_default();
        ds.sort();
        for d in ds {
            let pk = if d.join("package").is_dir() { d.join("package") } else { d.clone() };
            let Ok(meta) = std::fs::read(pk.join("metadata.json")) else { continue };
            let Ok(m) = serde_json::from_slice::<serde_json::Value>(&meta) else { continue };
            let Some(nombre) = m["family"].as_str() else { continue };
            let mut archivos: HashMap<u16, Vec<(PathBuf, &'static str)>> = HashMap::new(); let mut archivos_it: HashMap<u16, Vec<(PathBuf, &'static str)>> = HashMap::new();
            let mut fs: Vec<_> = std::fs::read_dir(pk.join("files")).map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).collect()).unwrap_or_default();
            fs.sort();
            for f in fs {
                let n = f.file_name().unwrap().to_string_lossy().to_string();
                let (r, it) = match (n.strip_suffix("-normal.woff2"), n.strip_suffix("-italic.woff2")) { (Some(r), _) => (r, false), (_, Some(r)) => (r, true), _ => continue };
                let (sub, rest) = if let Some(p) = r.rfind("-latin-ext-") { ("latin-ext", &r[p + 11..]) } else if let Some(p) = r.rfind("-latin-") { ("latin", &r[p + 7..]) } else { continue };
                let Ok(w) = rest.parse::<u16>() else { continue };
                if it { archivos_it.entry(w).or_default().push((f.clone(), sub)); } else { archivos.entry(w).or_default().push((f.clone(), sub)); }
            }
            if archivos.is_empty() { continue; }
            let mut pesos: Vec<u16> = archivos.keys().copied().collect();
            pesos.sort();
            let caras = pesos.iter().map(|&w| (w, OnceLock::new())).collect();
            let mut pesos_it: Vec<u16> = archivos_it.keys().copied().collect(); pesos_it.sort();
            let caras_it = pesos_it.iter().map(|&w| (w, OnceLock::new())).collect();
            familias.push(Arc::new(Familia { nombre: nombre.to_string(), pesos, src: 'g', cat: m["category"].as_str().unwrap_or("").to_string(), licencia: m["license"]["type"].as_str().unwrap_or("").to_string(), archivos, caras, pesos_it, archivos_it, caras_it, crudos: None, indice: HashMap::new(), incrustable: true }));
        }
        Catalogo { familias }
    }
    /// Las fuentes instaladas en el sistema (src 's'), de pago o no: en Windows las de %WINDIR%\\Fonts y las del usuario
    /// (%LOCALAPPDATA%\\Microsoft\\Windows\\Fonts); en Linux, /usr/share/fonts y ~/.local/share/fonts. Se leen sus tablas
    /// (nombre de la familia, grosor, estilo, permisos), no se copian: la app solo las usa si están instaladas.
    pub fn sistema() -> Vec<Arc<Familia>> { Catalogo::de_carpetas(&carpetas_sistema()) }
    /// Las fuentes (.ttf, .otf, .ttc) de unas carpetas (y sus subcarpetas), agrupadas por familia.
    pub fn de_carpetas(dirs: &[PathBuf]) -> Vec<Arc<Familia>> {
        use read_fonts::TableProvider;
        use read_fonts::types::NameId;
        let mut archivos: Vec<PathBuf> = Vec::new();
        let mut pila: Vec<PathBuf> = dirs.to_vec();
        while let Some(d) = pila.pop() { let Ok(r) = std::fs::read_dir(&d) else { continue }; for e in r.filter_map(|e| e.ok()) { let p = e.path();
            if p.is_dir() { if archivos.len() < 20000 { pila.push(p); } continue; }
            let ext = p.extension().map(|x| x.to_string_lossy().to_lowercase()).unwrap_or_default(); if matches!(ext.as_str(), "ttf" | "otf" | "ttc") { archivos.push(p); } } }
        archivos.sort();
        // familia → (grosor, cursiva) → (archivo, cara, incrustable)
        let mut g: std::collections::BTreeMap<String, std::collections::BTreeMap<(u16, bool), (PathBuf, u32, bool)>> = Default::default();
        for f in archivos {
            let Ok(b) = std::fs::read(&f) else { continue };
            let n = if b.starts_with(b"ttcf") && b.len() >= 12 { u32::from_be_bytes([b[8], b[9], b[10], b[11]]).min(64) } else { 1 };
            let datos = std::sync::Arc::new(b);
            for i in 0..n {
                let Some(font) = Font::new(datos.as_ref().clone(), i) else { continue };
                let nombre = |id: NameId| font.names().get(id).and_then(|x| x.english_or_first()).map(|l| l.name().chars().collect::<String>()).filter(|s| !s.trim().is_empty());
                let Some(fam) = nombre(NameId::TYPOGRAPHIC_FAMILY_NAME).or_else(|| nombre(NameId::FAMILY_NAME)) else { continue };
                let at = font.default_attributes();
                let wt = ((at.weight.value() / 100.0).round() as i32 * 100).clamp(100, 900) as u16;
                let it = !matches!(at.style, read_fonts::model::attribute::Style::Normal);
                let incr = font.tables().os2().map(|o| o.fs_type() & 0x000F != 0x0002).unwrap_or(true);
                g.entry(fam.trim().to_string()).or_default().entry((wt, it)).or_insert((f.clone(), i, incr));
            }
        }
        g.into_iter().map(|(nombre, caras_v)| {
            let (mut archivos, mut archivos_it): (HashMap<u16, Vec<(PathBuf, &'static str)>>, HashMap<u16, Vec<(PathBuf, &'static str)>>) = (HashMap::new(), HashMap::new());
            let mut indice = HashMap::new(); let mut incrustable = true;
            for ((wt, it), (f, i, incr)) in caras_v { if it { archivos_it.insert(wt, vec![(f, "")]); } else { archivos.insert(wt, vec![(f, "")]); } if i > 0 { indice.insert((wt, it), i); } incrustable &= incr; }
            let mut pesos: Vec<u16> = archivos.keys().copied().collect(); pesos.sort(); let mut pesos_it: Vec<u16> = archivos_it.keys().copied().collect(); pesos_it.sort();
            let caras = pesos.iter().map(|&w| (w, OnceLock::new())).collect(); let caras_it = pesos_it.iter().map(|&w| (w, OnceLock::new())).collect();
            Arc::new(Familia { nombre, pesos, src: 's', cat: String::new(), licencia: "sistema".into(), archivos, caras, pesos_it, archivos_it, caras_it, crudos: None, indice, incrustable })
        }).filter(|f| !f.pesos.is_empty() || !f.pesos_it.is_empty()).collect()
    }
    /// El catálogo con las fuentes del sistema añadidas (las que no tienen ya una familia con su nombre).
    pub fn con_sistema(mut self) -> Catalogo { let ya: std::collections::HashSet<String> = self.familias.iter().map(|f| f.nombre.clone()).collect();
        self.familias.extend(Catalogo::sistema().into_iter().filter(|f| !ya.contains(&f.nombre))); self }
    pub fn familia(&self, nombre: &str) -> Option<&Arc<Familia>> { self.familias.iter().find(|f| f.nombre == nombre) }
    pub fn cara(&self, nombre: &str, wt: u16) -> Option<Arc<Cara>> { self.familia(nombre)?.cara(wt) }
}
/// Dónde guarda el sistema sus fuentes.
pub fn carpetas_sistema() -> Vec<PathBuf> {
    let mut v = Vec::new();
    if cfg!(windows) {
        v.push(PathBuf::from(std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into())).join("Fonts"));
        if let Ok(l) = std::env::var("LOCALAPPDATA") { v.push(PathBuf::from(l).join("Microsoft").join("Windows").join("Fonts")); }
    } else {
        v.push(PathBuf::from("/usr/share/fonts")); v.push(PathBuf::from("/usr/local/share/fonts"));
        if let Ok(h) = std::env::var("HOME") { v.push(PathBuf::from(&h).join(".local/share/fonts")); v.push(PathBuf::from(&h).join(".fonts")); }
    }
    v
}
#[allow(dead_code)] fn _sync_check() { fn s<T: Send + Sync>() {} s::<Familia>(); }

#[cfg(test)]
mod pruebas_escala {
    use super::*;
    /// Una fuente del sistema cualquiera (las pruebas no traen las del catálogo); sin ninguna, la prueba no mira nada.
    fn alguna() -> Option<Arc<Cara>> { Catalogo::sistema().into_iter().find_map(|f| f.cara_cerca(400, false)) }
    #[test]
    fn la_escala_estrecha_avances_y_contornos() {
        let Some(c) = alguna() else { return };
        let k = 0.625; let e = c.escalada(k);
        assert!((e.esc - k).abs() < 1e-9); assert!(Arc::ptr_eq(&e, &c.escalada(k)), "la misma escala se guarda");
        let (a, b) = (c.ancho("Ministerio", 50.0, 0.0), e.ancho("Ministerio", 50.0, 0.0));
        assert!((b - k * a).abs() < 1e-3 * a, "avance {a} → {b}");
        // el espaciado entre letras va aparte, sin escalar
        assert!(((e.ancho("Ministerio", 50.0, 2.0) - b) - 2.0 * 10.0).abs() < 1e-6);
        let (pa, pb) = (c.trazo("Ministerio", 50.0, 0.0, 0.0, 0.0), e.trazo("Ministerio", 50.0, 0.0, 0.0, 0.0)); let (ba, bb) = (pa.bounds(), pb.bounds());
        assert!((bb.width() - k as f32 * ba.width()).abs() < 0.5 && (bb.height() - ba.height()).abs() < 1e-3);
        assert!(Arc::ptr_eq(&c.escalada(1.0), &c), "sin escala, la misma cara");
    }
    #[test]
    fn trazo_sin_deja_el_hueco_de_la_letra() {
        let Some(c) = alguna() else { return };
        let (p, xa, xb) = c.trazo_sin("hola", 40.0, 1.0, 0.0, 1).unwrap();
        let w_h = c.ancho("h", 40.0, 0.0);
        assert!((xa - (w_h + 1.0)).abs() < 1.0, "la «o» empieza tras la «h» y su espaciado: {xa}");
        assert!(xb > xa && (xb - xa - c.ancho("o", 40.0, 0.0)).abs() < 1.0);
        assert!(p.bounds().width() > 0.0);
    }
}
