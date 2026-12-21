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

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_medida_tolera_contraste_y_penaliza_tinta_ajena() {
        let m = Muestra {
            x: 0,
            y: 0,
            w: 2,
            h: 2,
            tinta: vec![1.0, 0.0, 0.0, 1.0],
            energia: 2.0,
        };
        let mismos = [127, 0, 0, 127];
        assert!(m.distancia(&mismos, 2, 0, 2.0 * (127.0f32 / 255.0).powi(2)) < 1e-5);
        assert_eq!(m.distancia(&[0, 255, 255, 0], 2, 0, 2.0), 1.0);
        assert!(m.distancia(&[255, 0, 255, 0, 255, 0], 3, 0, 3.0) > 0.18);
    }

    #[test]
    fn descarta_una_unica_muestra_y_cajas_sin_contraste() {
        let m = Muestra {
            x: 0,
            y: 0,
            w: 1,
            h: 1,
            tinta: vec![1.0],
            energia: 1.0,
        };
        assert!(votar(&[(m, "00-2")], &[], &[]).is_none());
        let src = Img::blanca(100, 40);
        let q = Prop {
            cx: 50.0,
            cy: 20.0,
            w: 80.0,
            h: 18.0,
            ..Default::default()
        };
        assert!(Muestra::de(&src, &q).is_none());
    }

    #[test]
    fn tinta_clara_y_oscura_con_borde_de_celda() {
        for (papel, tinta) in [(0u8, 255u8), (255u8, 0u8)] {
            let mut src = Img::blanca(50, 40);
            for y in 0..40 {
                for x in 0..50 {
                    let marca = x == 33 || ((15..=24).contains(&y) && (x == 18 || x == 19 || x == 28 || x == 29));
                    let k = (y * 50 + x) * 4;
                    src.rgba[k..k + 3].fill(if marca { tinta } else { papel });
                }
            }
            let q = Prop {
                cx: 25.0,
                cy: 20.0,
                w: 20.0,
                h: 14.0,
                ..Default::default()
            };
            let m = Muestra::de(&src, &q).unwrap();
            assert_eq!((m.x, m.y, m.w, m.h), (18, 15, 12, 10));
            assert_eq!(m.energia, 40.0);
            assert!(Muestra::de(&src, &Prop { ang: 0.1, ..q }).is_none());
        }
    }

    /// Prueba aislada de identificación. RECREAR_CIFRAS apunta al directorio de
    /// cifras_generar.py. La lista de candidatos es la de la app. Solo se dan
    /// cajas y transcripciones, nunca familia, peso o cuerpo. Las abstenciones
    /// y las cajas que no se pueden medir cuentan como fallos en la métrica.
    #[test]
    #[ignore = "requiere RECREAR_FUENTES, RECREAR_CIFRAS y RECREAR_PARTE (train o holdout)"]
    fn identificar_cifras_con_cajas_conocidas() {
        use serde_json::Value;
        use std::path::PathBuf;
        let dir = PathBuf::from(std::env::var_os("RECREAR_CIFRAS").unwrap());
        let parte = std::env::var("RECREAR_PARTE").unwrap();
        assert!(matches!(parte.as_str(), "train" | "holdout"));
        let cat = crate::fuentes::Catalogo::cargar(&PathBuf::from(std::env::var_os("RECREAR_FUENTES").unwrap()));
        let candidatas: Vec<_> = crate::ocr::fams_de(&cat.familias)
            .into_iter()
            .filter(|f| super::super::COMUNES.contains(&f.f.nombre.as_str()))
            .collect();
        let casos: Vec<Value> = serde_json::from_slice(&std::fs::read(dir.join("muestra.json")).unwrap()).unwrap();
        let mut n = 0;
        for caso in casos.iter().filter(|c| c["parte"] == parte) {
            let img = recrear_nucleo::entrada::abrir_archivo(&dir.join(caso["archivo"].as_str().unwrap())).unwrap();
            let src = Img {
                rgba: img.rgba,
                w: img.w,
                h: img.h,
            };
            let mut total = 0;
            let mut muestras = vec![];
            for l in caso["lineas"].as_array().unwrap() {
                let t = l["texto"].as_str().unwrap();
                if t.chars().filter(|c| c.is_alphabetic()).count() > 1
                    || t.chars().filter(|c| c.is_ascii_digit()).count() < 2
                {
                    continue;
                }
                total += 1;
                let [x, y, x2, y2] = [0, 1, 2, 3].map(|i| l["caja"][i].as_f64().unwrap());
                let q = Prop {
                    cx: (x + x2) * 0.5,
                    cy: (y + y2) * 0.5,
                    w: x2 - x,
                    h: y2 - y,
                    ..Default::default()
                };
                if let Some(m) = Muestra::de(&src, &q) {
                    muestras.push((m, t));
                }
            }
            let resultado = votar(&muestras[..muestras.len().min(10)], &[], &candidatas);
            let cuerpo = caso["cuerpo"].as_f64().unwrap();
            let mut tamanos = 0;
            let (familia, peso) = if let Some(r) = resultado {
                for (m, t) in &muestras {
                    if r.medir(m, t).is_some_and(|a| a.error < UMBRAL && a.size == cuerpo) {
                        tamanos += 1;
                    }
                }
                (r.cara.fam.clone(), r.cara.wt)
            } else {
                (String::new(), 0)
            };
            println!(
                "CIFRAS {}",
                serde_json::json!({"id":caso["image_id"],"pista":caso["pista"],"lineas":total,"familia":familia,"familia_ok":caso["familia"]==familia,"peso":peso,"peso_ok":caso["grosor"]==peso,"cuerpo_ok":tamanos})
            );
            n += 1;
        }
        assert!(n > 0);
    }
    /// Una hoja ya bien identificada. El voto no debe convertir a la fuente
    /// mayoritaria las fechas ni los importes que usan otro tipo o peso.
    #[test]
    #[ignore = "requiere RECREAR_FUENTES con Arimo, Cousine y Tinos"]
    fn conserva_fechas_e_importes_en_un_documento_mixto() {
        use crate::ocr::Fuente;
        let dir = std::path::PathBuf::from(std::env::var_os("RECREAR_FUENTES").unwrap());
        let cat = crate::fuentes::Catalogo::cargar(&dir);
        let candidatas: Vec<_> = crate::ocr::fams_de(&cat.familias)
            .into_iter()
            .filter(|f| super::super::COMUNES.contains(&f.f.nombre.as_str()))
            .collect();
        let datos = [
            ("Arimo", 400, 20.0, "00-14"),
            ("Arimo", 400, 20.0, "00-27"),
            ("Arimo", 400, 20.0, "03-89"),
            ("Arimo", 400, 20.0, "01-12"),
            ("Cousine", 700, 16.0, "15/07/2025"),
            ("Tinos", 400, 23.0, "1.234,56 €"),
        ];
        let mut src = Img::blanca(240, datos.len() * 48);
        let mut filas = vec![];
        for (i, (nombre, wt, size, text)) in datos.iter().copied().enumerate() {
            let fam = cat.familia(nombre).unwrap().clone();
            let x = 24.0;
            let y = i as f64 * 48.0 + 32.0;
            let path = fam.cara(wt).unwrap().trazo(text, size, 0.0, x, y);
            let b = path.compute_tight_bounds();
            let mut tin = crate::lienzo::Tinta::nueva(src.w, src.h);
            for (p, &a) in src.rgba.chunks_exact_mut(4).zip(tin.pintar(&path)) {
                if a > 0 {
                    p[..3].fill(255 - a);
                }
            }
            let p = Prop {
                text: text.into(),
                cx: (b.left() + b.right()) as f64 / 2.0,
                cy: (b.top() + b.bottom()) as f64 / 2.0,
                w: b.width() as f64,
                h: b.height() as f64,
                ..Default::default()
            };
            let f = Fuente {
                fam,
                wt,
                src: 's',
                size,
                sp: 0.0,
                x,
                y,
                ang: 0.0,
                fill: "#000000".into(),
                sg: 0.0,
                sg_px: 0.0,
                cand: vec![],
                bg: "#ffffff".into(),
                sc: 1.0,
                text: text.into(),
                wsc: None,
                part: None,
                list: vec![],
                it: false,
                ws: 0.0,
                esc: 1.0,
            };
            filas.push(Fila {
                p,
                i,
                f: Some(f),
                fs: None,
                text: text.into(),
                read_text: None,
                variant: None,
                kept_read: None,
            });
        }
        let indices: Vec<_> = (0..filas.len()).collect();
        assert!(
            elegir(&src, &filas, &indices, &candidatas).is_some(),
            "no se probó el voto por píxeles"
        );
        super::super::fuente_de_lo_corto(&src, &mut filas, &candidatas, &vec![None; datos.len()]);
        for (fila, esperado) in filas.iter().zip(datos) {
            let f = fila.f.as_ref().unwrap();
            assert_eq!((f.nombre(), f.wt, f.size, f.text.as_str()), esperado);
        }
    }
}
