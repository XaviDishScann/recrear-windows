//! Comprueba si los glifos de un rótulo pequeño estaban ajustados a la
//! cuadrícula de píxeles. La decisión usa exclusivamente la línea original.
//! La geometría vectorial, el texto y los avances de HarfRust se conservan.
use super::{Caja, Run, cara_caja, maquetar, rgb};
use crate::fuentes::{Cara, Catalogo};
use crate::lienzo::Img;
use harfrust::font::{Kind, Source};
use skia_safe::{
    AlphaType, Canvas, Color, ColorType, Font, FontHinting, FontMgr, ImageInfo, Paint, Point,
    Typeface, surfaces,
};
use std::collections::HashMap;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Perfil {
    #[serde(skip)]
    cara: Option<Typeface>,
    trozo: usize,
    tam: f64,
    familia: String,
    peso: u16,
    it: bool,
    #[serde(with = "pista")]
    modo: FontHinting,
    dy: f32,
}

#[derive(Default)]
pub(super) struct Tipos {
    gestor: Option<FontMgr>,
    cargados: HashMap<(String, u16, bool, usize), Typeface>,
}

impl Tipos {
    fn obtener(&mut self, cara: &Cara, it: bool, t: usize) -> Option<Typeface> {
        let llave = (cara.fam.clone(), cara.wt, it, t);
        if let Some(tipo) = self.cargados.get(&llave) {
            return Some(tipo.clone());
        }
        let f = &cara.trozos.get(t)?.font;
        let (Source::Blob(bytes), Kind::Sfnt(_, n)) = (f.source(), f.kind()) else {
            return None;
        };
        if n > i32::MAX as u32 || bytes.len() > 8_000_000 || self.cargados.len() >= 16 {
            return None;
        }
        let gestor = self.gestor.get_or_insert_with(FontMgr::new);
        let tipo = gestor.new_from_data(skia_safe::Data::new_copy(bytes), n)?;
        self.cargados.insert(llave, tipo.clone());
        Some(tipo)
    }
}

// No se retoca el texto complejo, girado, extendido ni con ajustes manuales.
fn apta(e: &Caja) -> bool {
    e.is_doc
        && !e.del
        && e.doc_geo.len() == 1
        && e.segs.len() == 1
        && e.t.is_none()
        && (7.0..=40.0).contains(&e.size)
        && e.size.fract() == 0.0
        && e.tracking == 0.0
        && e.esc == 1.0
        && e.shift == 0.0
        && e.ws == 0.0
        && e.max_width == 0.0
        && e.justo == 0.0
        && e.segs[0].len() <= 120
        && !e.segs[0].contains(['\n', '\r', '\t'])
}

struct Forma {
    ids: Vec<u16>,
    puntos: Vec<Point>,
    trozo: usize,
}

impl Forma {
    fn de(r: &Run, cara: &Cara) -> Option<Self> {
        if r.tr != 0.0 || r.ws != 0.0 || !r.x.is_finite() || !(1.0..=480.0).contains(&r.w) {
            return None;
        }
        let glifos = cara.componer(&r.t, false);
        let trozo = glifos.glifos.first()?.trozo;
        if glifos
            .glifos
            .iter()
            .any(|g| g.trozo != trozo || g.gid == 0 || g.gid > 65535 || g.rtl)
        {
            return None;
        }
        let ids = glifos.glifos.iter().map(|g| g.gid as u16).collect();
        // El avance se cuantiza en 26.6 *antes* de acumularlo. Un sesgo
        // de posición aprendido con una palabra no se traslada a la siguiente.
        let mut pos = 0.;
        let mut anterior = 0.;
        let puntos = glifos
            .glifos
            .iter()
            .map(|g| {
                let avance = (g.origen - anterior) * r.size as f32;
                anterior = g.origen;
                pos += (avance * 64.).round() / 64.;
                Point::new(pos + (g.x - g.origen) * r.size as f32, g.y * r.size as f32)
            })
            .collect();
        Some(Self {
            ids,
            puntos,
            trozo: trozo as usize,
        })
    }

    fn pintar(&self, cv: &Canvas, p: &Perfil, x: f32, y: f32) {
        let Some(cara) = p.cara.clone() else { return };
        let mut f = Font::new(cara, p.tam as f32);
        f.set_subpixel(false)
            .set_hinting(p.modo)
            .set_edging(skia_safe::font::Edging::AntiAlias);
        let posiciones: Vec<_> = self
            .puntos
            .iter()
            .map(|g| Point::new((x + g.x).round(), (y + p.dy + g.y).round()))
            .collect();
        // Gris sobre alfa evita que el contraste específico de una pantalla
        // altere la cobertura. El color real se aplica al componer la máscara.
        let mut pa = Paint::default();
        pa.set_color(Color::GRAY);
        cv.clear(Color::TRANSPARENT);
        cv.draw_glyphs_at(&self.ids, posiciones.as_slice(), (0., 0.), &f, &pa);
    }
}

fn distancia(tinta: &[f32], energia: f32, alfa: &[u8]) -> f32 {
    let mut prod = 0.0;
    let mut masa = 0.0;
    for (&a, &t) in alfa.iter().zip(tinta) {
        prod += a as f32 * t;
        masa += (a as f32) * (a as f32);
    }
    if masa <= 0.0 || energia <= 0.0 {
        1.0
    } else {
        (1.0 - prod / (masa * energia).sqrt()).max(0.0)
    }
}

fn alfa(w: usize, h: usize) -> ImageInfo {
    ImageInfo::new(
        (w as i32, h as i32),
        ColorType::Alpha8,
        AlphaType::Premul,
        None,
    )
}

fn estimar(e: &Caja, src: &Img, cat: &Catalogo, tipos: &mut Tipos) -> Option<Perfil> {
    if !apta(e) || e.segs[0].chars().filter(|c| c.is_alphanumeric()).count() < 3 {
        return None;
    }
    let geo = &e.doc_geo[0];
    let fg = rgb(&e.fill);
    let bg = rgb(&geo.bg);
    let delta: [f64; 3] = std::array::from_fn(|k| fg[k] - bg[k]);
    let contraste: f64 = delta.iter().map(|v| v * v).sum();
    if contraste < 3.0 * 50.0 * 50.0 {
        return None;
    }
    let [cx, cy, an, al, _] = geo.p;
    if !(5.0..=480.0).contains(&an) || !(4.0..=72.0).contains(&al) {
        return None;
    }
    let x = (cx - 0.5 * an - 1.).floor() as usize;
    let y = (cy - 0.5 * al - 1.).floor() as usize;
    let w = ((cx + 0.5 * an + 1.).ceil() as usize)
        .min(src.w)
        .checked_sub(x)?;
    let h = ((cy + 0.5 * al + 1.).ceil() as usize)
        .min(src.h)
        .checked_sub(y)?;
    if !(5..=485).contains(&w) || !(4..=76).contains(&h) {
        return None;
    }
    let mut tinta = Vec::with_capacity(w * h);
    for j in y..y + h {
        for i in x..x + w {
            let rgb = src.px(i, j);
            let v: f64 = (0..3).map(|k| delta[k] * (rgb[k] as f64 - bg[k])).sum();
            tinta.push((v / contraste).clamp(0., 1.) as f32);
        }
    }
    let energia: f32 = tinta.iter().map(|t| t * t).sum();
    if energia < 6.0 {
        return None;
    }
    let cara = cara_caja(cat, e)?;
    let l = maquetar(e, cat);
    let r = l.lines.first()?.runs.first()?;
    let forma = Forma::de(r, &cara)?;
    let info = alfa(w, h);
    let mut s = surfaces::raster(&info, None, None)?;
    let (ox, oy) = ((r.x - x as f64) as f32, (e.y - y as f64) as f32);
    let mut buf = vec![0; w * h];
    let mut pa = Paint::default();
    pa.set_color(Color::GRAY).set_anti_alias(true);
    let libre = cara.trazo(&r.t, r.size, 0.0, ox as f64, oy as f64);
    s.canvas().clear(Color::TRANSPARENT).draw_path(&libre, &pa);
    if !s.read_pixels(&info, &mut buf, w, (0, 0)) {
        return None;
    }
    let base = distancia(&tinta, energia, &buf);
    if base < 0.006 {
        return None;
    }
    let mut perfil = Perfil {
        cara: Some(tipos.obtener(&cara, e.it, forma.trozo)?),
        trozo: forma.trozo,
        tam: e.size,
        familia: e.font.clone(),
        peso: e.wt,
        it: e.it,
        modo: FontHinting::Normal,
        dy: 0.0,
    };
    // Exige una reducción de al menos 26 % de la distancia al original y
    // similitud coseno por encima de 0,91, sin probar el texto sustituto.
    let mut limite = (base * 0.74).min(0.09);
    let mut mejor = None;
    for dy in [0., -1., 1.] {
        perfil.dy = dy;
        for modo in [FontHinting::Normal, FontHinting::Slight, FontHinting::None] {
            perfil.modo = modo;
            forma.pintar(s.canvas(), &perfil, ox, oy);
            if !s.read_pixels(&info, &mut buf, w, (0, 0)) {
                return None;
            }
            let error = distancia(&tinta, energia, &buf);
            if error < limite {
                mejor = Some(perfil.clone());
                limite = error;
            }
        }
    }
    mejor
}

pub(super) fn calibrar(cajas: &mut [Caja], src: &Img, cat: &Catalogo) {
    if std::env::var_os("RECREAR_SIN_AJUSTE_RASTER").is_some() {
        return;
    }
    let mut tipos = Tipos::default();
    for e in cajas {
        e.raster = estimar(e, src, cat, &mut tipos);
    }
}

pub(super) fn pintar(
    cv: &Canvas,
    e: &Caja,
    cara: &Cara,
    r: &Run,
    y: f64,
    pa: &Paint,
) -> Option<()> {
    if e.peso_fino.is_some() { return None; }
    let p = e.raster.as_ref()?;
    if p.tam != r.size
        || p.familia != e.font
        || p.peso != e.wt
        || p.it != e.it
        || !apta(e)
        || !cv.local_to_device_as_3x3().is_translate()
    {
        return None;
    }
    let forma = Forma::de(r, cara)?;
    if forma.trozo != p.trozo {
        return None;
    }
    let borde = (1. + e.size).ceil() as usize;
    let info = alfa(2 * borde + r.w.ceil() as usize, 3 * borde);
    let mut s = surfaces::raster(&info, None, None)?;
    let x0 = r.x.floor() - borde as f64;
    let y0 = y.floor() - (2 * borde) as f64;
    forma.pintar(s.canvas(), p, (r.x - x0) as f32, (y - y0) as f32);
    cv.draw_image(s.image_snapshot(), (x0 as f32, y0 as f32), Some(pa));
    Some(())
}

// Un proyecto conserva el ajuste elegido, nunca los punteros nativos de Skia.
mod pista {
    use super::FontHinting;
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(v: &FontHinting, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_u8(match *v {
            FontHinting::None => 0,
            FontHinting::Slight => 1,
            FontHinting::Normal => 2,
            _ => return Err(serde::ser::Error::custom("Pista de trazado desconocida")),
        })
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<FontHinting, D::Error> {
        match u8::deserialize(d)? {
            0 => Ok(FontHinting::None),
            1 => Ok(FontHinting::Slight),
            2 => Ok(FontHinting::Normal),
            _ => Err(serde::de::Error::custom("Pista de trazado desconocida")),
        }
    }
}

impl Perfil {
    pub(super) fn familia(&self) -> &str { &self.familia }

    pub(super) fn restaurar(&mut self, cat: &crate::fuentes::Catalogo, tipos: &mut Tipos) -> Result<(), String> {
        if !(0.0 < self.tam && self.tam <= 4096.0 && self.dy.abs() <= 1.0) {
            return Err("Perfil de letra fuera de rango".into());
        }
        let tipo = cat.familia(&self.familia)
            .and_then(|f| f.cara_cerca(self.peso, self.it))
            .and_then(|cara| tipos.obtener(&cara, self.it, self.trozo))
            .ok_or_else(|| format!("No se pudo restaurar el perfil de la fuente {}", self.familia))?;
        self.cara = Some(tipo);
        Ok(())
    }
}
