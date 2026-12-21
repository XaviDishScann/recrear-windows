//! El documento como PDF (Skia, el mismo motor que pinta el PNG): una página por escena, del tamaño del documento a su
//! resolución (96 ppp si no se sabe). Lo que se ve son trazados vectoriales con los mismos nodos que el PNG; el fondo
//! reconstruido y los QR, sus tramos de píxeles enteros como rectángulos (un solo trazado por pieza: sin rayas entre
//! tramos al ampliar); y el texto de las cajas, texto de verdad (se puede seleccionar, copiar y buscar): los mismos glifos
//! y en las mismas posiciones que el PNG, con la fuente incrustada (Skia solo incrusta lo que la licencia de la fuente
//! permite; si no, dibuja los contornos). Una cara que Skia no pueda cargar se dibuja con sus contornos, como en el PNG.
use crate::editable::{cara_caja, maquetar, Caja, EscenaDoc, Pieza, CAPA_OCULTA};
use crate::fuentes::{Cara, Catalogo};
use skia_safe::{Canvas, Font, FontHinting, FontMgr, GlyphId, Paint, PathBuilder, PathFillType, Point, Rect, Typeface};
use std::collections::HashMap;
use std::sync::Arc;

fn color(hex: &str) -> skia_safe::Color { let v = u32::from_str_radix(hex.get(1..7).unwrap_or("000000"), 16).unwrap_or(0); skia_safe::Color::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8) }

/// Tamaño de la página en puntos (1/72 de pulgada) para un documento de `w` × `h` píxeles a `dpi` (0: 96 ppp).
pub fn tam_pagina(w: f64, h: f64, dpi: u32) -> (f32, f32) {
    let d = if dpi == 0 { 96.0 } else { dpi as f64 };
    ((w * 72.0 / d) as f32, (h * 72.0 / d) as f32)
}

/// Las caras de Skia hechas de los bytes de cada trozo de fuente (se cargan una vez por PDF).
#[derive(Default)]
struct Caras { hechas: HashMap<(usize, u16), Option<Typeface>>, mgr: Option<FontMgr> }
impl Caras {
    fn de(&mut self, cara: &Arc<Cara>, trozo: u16) -> Option<Typeface> {
        let clave = (Arc::as_ptr(&cara.trozos) as *const u8 as usize, trozo);
        if let Some(t) = self.hechas.get(&clave) { return t.clone(); }
        let mgr = self.mgr.get_or_insert_with(FontMgr::new).clone();
        let tz = cara.trozos.get(trozo as usize);
        let t = tz.and_then(|tz| match tz.font.source() {
            harfrust::font::Source::Blob(b) => mgr.new_from_data(skia_safe::Data::new_copy(b.as_ref()), Some(tz.indice)),
            _ => None,
        });
        self.hechas.insert(clave, t.clone()); t
    }
}

fn pieza(cv: &Canvas, e: &Pieza) {
    let mut pa = Paint::default(); pa.set_color(color(&e.fill));
    let mut pb = PathBuilder::new();
    if let Some(r) = &e.runs {
        // los tramos (1 px de alto) unidos verticalmente en rectángulos: mismo área, menos rectángulos
        let mut abiertos: HashMap<(i32, i32), (i32, i32)> = HashMap::new(); // (x, largo) → (y0, y1)
        let mut rects: Vec<(i32, i32, i32, i32)> = vec![];
        let mut ts: Vec<&[i32]> = r.chunks_exact(3).collect(); ts.sort_by_key(|t| (t[1], t[0]));
        for t in ts {
            let k = (t[0], t[2]);
            match abiertos.get_mut(&k) { Some(v) if v.1 == t[1] => v.1 += 1, _ => { if let Some(v) = abiertos.insert(k, (t[1], t[1] + 1)) { rects.push((k.0, v.0, k.1, v.1 - v.0)); } } }
        }
        for (k, v) in abiertos { rects.push((k.0, v.0, k.1, v.1 - v.0)); }
        rects.sort();
        for (x, y, w, h) in rects { pb.add_rect(Rect::from_xywh(x as f32, y as f32, w as f32, h as f32), None, None); }
        let p = pb.detach();
        pa.set_anti_alias(false); cv.draw_path(&p, &pa);
        return;
    }
    for sp in &e.paths { let n = sp.len(); if n == 0 { continue; } pb.move_to((sp[0].x as f32, sp[0].y as f32));
        for j in 0..n { let (a, b) = (&sp[j], &sp[(j + 1) % n]); pb.cubic_to((a.ox as f32, a.oy as f32), (b.ix as f32, b.iy as f32), (b.x as f32, b.y as f32)); } pb.close(); }
    let mut p = pb.detach(); p.set_fill_type(PathFillType::EvenOdd);
    pa.set_anti_alias(true); cv.draw_path(&p, &pa);
}

/// Una caja de texto: cada tramo como glifos de verdad con la fuente de su trozo (mismas posiciones que trazo_ws del PNG).
fn caja(cv: &Canvas, e: &Caja, cat: &Catalogo, caras: &mut Caras, texto_real: &mut bool) {
    let Some(cara) = cara_caja(cat, e) else { return };
    let l = maquetar(e, cat);
    cv.save();
    if let Some(t) = e.t.as_ref().filter(|t| t.dx != 0.0 || t.dy != 0.0 || t.rot != 0.0) {
        let (px, py) = (e.bb[0] + e.bb[2] / 2.0, e.bb[1] + e.bb[3] / 2.0);
        cv.translate(((px + t.dx) as f32, (py + t.dy) as f32)); cv.rotate(t.rot as f32, None); cv.translate((-px as f32, -py as f32));
    }
    let mut pa = Paint::default(); pa.set_anti_alias(true); pa.set_color(color(&e.fill));
    for ln in &l.lines { for r in &ln.runs {
        if r.t.trim().is_empty() { continue; }
        let (x, y) = (r.x, ln.y - r.shift);
        let c = cara.componer(&r.t, r.tr.abs() > 1e-9);
        let chars: Vec<char> = r.t.chars().collect();
        let mut nsp = vec![0usize; chars.len() + 1];
        for (i, ch) in chars.iter().enumerate() { nsp[i + 1] = nsp[i] + (*ch == ' ') as usize; }
        // los bytes donde empieza cada carácter: los «clusters» que unen cada glifo con su texto (para copiar)
        let offs: Vec<u32> = r.t.char_indices().map(|(b, _)| b as u32).collect();
        // las caras de Skia de cada trozo; si falta alguna, la línea entera con sus contornos (como el PNG)
        let mut tfs: HashMap<u16, Typeface> = HashMap::new();
        let todo_ok = c.glifos.iter().all(|g| tfs.contains_key(&g.trozo) || match caras.de(&cara, g.trozo) { Some(tf) => { tfs.insert(g.trozo, tf); true } None => false });
        if !todo_ok { cv.draw_path(&cara.trazo_ws(&r.t, r.size, r.tr, r.ws, x, y), &pa); }
        // por trozos de la misma fuente seguidos
        let mut i = 0;
        while todo_ok && i < c.glifos.len() {
            let t = c.glifos[i].trozo; let mut j = i + 1; while j < c.glifos.len() && c.glifos[j].trozo == t { j += 1; }
            let gs = &c.glifos[i..j];
            let mut f = Font::from_typeface(tfs[&t].clone(), r.size as f32);
            f.set_scale_x(cara.esc as f32); f.set_subpixel(true); f.set_hinting(FontHinting::None); f.set_linear_metrics(true);
            f.set_edging(skia_safe::font::Edging::AntiAlias);
            let ids: Vec<GlyphId> = gs.iter().map(|g| g.gid as GlyphId).collect();
            let pos: Vec<Point> = gs.iter().map(|g| Point::new((x + g.x as f64 * r.size + r.tr * g.ch as f64 + r.ws * nsp[(g.ch as usize).min(chars.len())] as f64) as f32, (y + g.y as f64 * r.size) as f32)).collect();
            // el texto de este trozo y, por glifo, dónde empieza su carácter dentro de él (para copiar el texto)
            let (c0, c1) = (gs.iter().map(|g| g.ch).min().unwrap_or(0) as usize, gs.iter().map(|g| g.ch).max().unwrap_or(0) as usize + 1);
            let b0 = offs.get(c0).copied().unwrap_or(0); let b1 = offs.get(c1).copied().unwrap_or(r.t.len() as u32).max(b0);
            let sub = &r.t[b0 as usize..b1 as usize];
            let cl: Vec<u32> = gs.iter().map(|g| offs.get(g.ch as usize).copied().unwrap_or(b0).saturating_sub(b0)).collect();
            cv.draw_glyphs_utf8(&ids, &pos, &cl, sub, (0.0, 0.0), &f, &pa);
            i = j;
        }
        if !todo_ok { *texto_real = false; }
    } }
    cv.restore();
}

/// Una página: el fondo, las piezas a la vista y las cajas que ya no son la línea original, en el orden del PNG.
fn pagina(cv: &Canvas, sc: &EscenaDoc, cat: &Catalogo, caras: &mut Caras, texto_real: &mut bool) {
    let mut bg = Paint::default(); bg.set_color(color(&sc.background));
    cv.draw_rect(Rect::from_wh(sc.w as f32, sc.h as f32), &bg);
    let mut els: Vec<(u8, f64, usize, bool)> = sc.piezas.iter().enumerate().filter(|(_, e)| !e.del && e.layer != CAPA_OCULTA).map(|(i, e)| (e.layer, e.z, i, false))
        .chain(sc.cajas.iter().enumerate().filter(|(_, e)| !e.del && !e.doc_clean).map(|(i, e)| (e.layer, e.z, i, true))).collect();
    els.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.partial_cmp(&b.1).unwrap()));
    for (_, _, i, es_caja) in els { if es_caja { caja(cv, &sc.cajas[i], cat, caras, texto_real); } else { pieza(cv, &sc.piezas[i]); } }
}

/// Las páginas de un PDF que se está escribiendo (ver `escribir`).
pub struct Paginas<'a> { doc: Option<skia_safe::Document<'a>>, caras: Caras, texto_real: bool, dpi: u32, cat: &'a Catalogo, n: usize }

impl Paginas<'_> {
    /// Añade la escena como una página nueva, del tamaño del documento a la resolución del PDF.
    pub fn pagina(&mut self, sc: &EscenaDoc) {
        let Some(doc) = self.doc.take() else { return };
        let (pw, ph) = tam_pagina(sc.w, sc.h, self.dpi);
        let mut p = doc.begin_page((pw, ph), None);
        { let cv = p.canvas(); cv.scale((pw / sc.w as f32, ph / sc.h as f32)); pagina(cv, sc, self.cat, &mut self.caras, &mut self.texto_real); }
        self.doc = Some(p.end_page()); self.n += 1;
    }
    pub fn n(&self) -> usize { self.n }
}

/// Escribe un PDF con las páginas que `producir` vaya añadiendo (una por escena, sin guardarlas todas: sirve para lotes
/// grandes), todas a la misma resolución `dpi` (0 = 96 ppp). Devuelve el PDF y si todo el texto salió como texto de
/// verdad (false: alguna cara se dibujó con sus contornos).
pub fn escribir<R>(dpi: u32, cat: &Catalogo, producir: impl FnOnce(&mut Paginas) -> R) -> (Vec<u8>, bool, R) {
    let mut buf: Vec<u8> = vec![];
    let md = skia_safe::pdf::Metadata { creator: format!("Recrear {}", env!("CARGO_PKG_VERSION")), producer: "Recrear (Skia PDF)".into(),
        raster_dpi: Some(if dpi == 0 { 96.0 } else { dpi as f32 }), ..Default::default() };
    let (real, r) = {
        let doc = skia_safe::pdf::new_document(&mut buf, Some(&md));
        let mut pg = Paginas { doc: Some(doc), caras: Caras::default(), texto_real: true, dpi, cat, n: 0 };
        let r = producir(&mut pg);
        let real = pg.texto_real;
        if let Some(d) = pg.doc.take() { d.close(); }
        (real, r)
    };
    (buf, real, r)
}

/// El PDF de varias escenas, una por página (ver `escribir`).
pub fn pdf(escenas: &[&EscenaDoc], cat: &Catalogo, dpi: u32) -> (Vec<u8>, bool) {
    let (b, real, _) = escribir(dpi, cat, |pg| for sc in escenas { pg.pagina(sc) });
    (b, real)
}
