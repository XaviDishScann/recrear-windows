//! Ajuste visual de una línea, a resolución nativa. Solo se varía el peso.
//! El resultado es una propuesta, no una identificación de la fuente original.
use super::{Estudio, Ref, ed, lienzo};
use skia_safe::{AlphaType, Color, ColorType, ImageInfo, surfaces};

/// En un fondo aproximadamente uniforme, proyectamos el color de cada píxel
/// sobre el segmento entre fondo y tinta. El alfa premultiplicado permite
/// comparar también un rótulo opaco sobre un soporte transparente.
fn cobertura(
    pixeles: &[u8],
    ancho: usize,
    zona: [usize; 4],
    tinta: Color,
) -> Result<Vec<u8>, String> {
    let [x, y, w, h] = zona;
    let filas = || (y..y + h).map(|j| &pixeles[(j * ancho + x) * 4..(j * ancho + x + w) * 4]);
    let premul = |p: &[u8]| {
        let a = i32::from(p[3]);
        let canal = |i: usize| (i32::from(p[i]) * a + 127) / 255;
        [canal(0), canal(1), canal(2), a]
    };
    let mut hist = [[0usize; 256]; 4];
    for fila in filas() {
        for p in fila.chunks_exact(4) {
            for (a, v) in hist.iter_mut().zip(premul(p)) {
                a[v as usize] += 1;
            }
        }
    }
    let bg = hist.map(|a| {
        let mut n = 0;
        a.iter()
            .position(|v| {
                n += v;
                n > w * h / 2
            })
            .unwrap_or(0) as i32
    });
    let fg = [tinta.r(), tinta.g(), tinta.b(), 255].map(i32::from);
    let eje = [0, 1, 2, 3].map(|k| fg[k] - bg[k]);
    let den = eje.iter().map(|v| v * v).sum::<i32>();
    if den < 12 * 12 {
        return Err("No se distingue la tinta del fondo. Revisa el color del texto.".into());
    }
    let mut resultado = Vec::with_capacity(w * h);
    for fila in filas() {
        for p in fila.chunks_exact(4) {
            let c = premul(p);
            let dot = (0..4).map(|k| (c[k] - bg[k]) * eje[k]).sum::<i32>();
            resultado.push(((dot.clamp(0, den) * 255 + den / 2) / den) as u8);
        }
    }
    Ok(resultado)
}

fn energia(a: &[u8]) -> u64 {
    a.iter().map(|&v| u64::from(v) * u64::from(v)).sum()
}

/// Dice continuo, equivalente a uno menos el error cuadrático normalizado.
/// Los píxeles donde ambas máscaras están vacías no cuentan como aciertos.
fn calidad(refe: &[u8], norma: u64, alfa: &[u8]) -> f64 {
    let mut producto = 0u64;
    let mut den = norma;
    for (&r, &m) in refe.iter().zip(alfa) {
        producto += u64::from(r) * u64::from(m);
        den += u64::from(m) * u64::from(m);
    }
    (2 * producto) as f64 / den.max(1) as f64
}

/// Las coordenadas son centésimas de peso. El muestreo global evita suponer
/// que los cambios de ancho de los glifos producen un error monotónico.
fn buscar(
    rango: (f64, f64),
    inicial: f64,
    candidatos: &[u16],
    mut medir: impl FnMut(f64) -> f64,
) -> Result<f64, String> {
    let lo = (rango.0 * 100.).ceil() as i32;
    let hi = (rango.1 * 100.).floor() as i32;
    if !(100..=100_000).contains(&lo) || hi < lo || hi > 100_000 {
        return Err("Rango de peso no válido.".into());
    }
    let centro = ((inicial * 100.).round() as i32).clamp(lo, hi);
    let mut vistos = std::collections::BTreeSet::new();
    let mut mejor = (centro, -1.);
    let mut peor = 1_f64;
    let mut probar = |k: i32, mejor: &mut (i32, f64)| {
        if k < lo || k > hi || !vistos.insert(k) {
            return;
        }
        let nota = medir(k as f64 / 100.);
        if !nota.is_finite() || nota < 0. {
            return;
        }
        peor = peor.min(nota);
        if nota > mejor.1 || (nota == mejor.1 && (k - centro).abs() < (mejor.0 - centro).abs()) {
            *mejor = (k, nota);
        }
    };
    probar(centro, &mut mejor);
    probar(lo, &mut mejor);
    probar(hi, &mut mejor);
    let mut caras = candidatos.to_vec();
    caras.sort_unstable();
    caras.dedup();
    for &c in &caras {
        probar(i32::from(c) * 100, &mut mejor);
    }
    // En una familia estática, al rebasar el punto medio cambia la cara
    // de partida. Muestreamos ambos lados de esa discontinuidad.
    for par in caras.windows(2) {
        let medio = (i32::from(par[0]) + i32::from(par[1])) * 50;
        probar(medio, &mut mejor);
        probar(medio + 1, &mut mejor);
    }
    for k in (lo..=hi).step_by(5000) {
        probar(k, &mut mejor);
    }
    for paso in [1000, 200, 40, 8, 2, 1] {
        let base = mejor.0;
        for j in -4..=4 {
            probar(base + j * paso, &mut mejor);
        }
    }
    if mejor.1 < 0.42 {
        return Err(
            "Coincidencia insuficiente. Revisa la familia, el tamaño y la posición de la línea."
                .into(),
        );
    }
    if mejor.1 - peor < 1e-6 {
        return Err("La imagen no permite distinguir estos grosores.".into());
    }
    Ok(mejor.0 as f64 / 100.)
}

impl Estudio {
    /// Estima un grosor por comparación con el lienzo original, sin editarlo.
    pub fn sugerir_peso(&self, i: usize) -> Result<f64, String> {
        let cat = self
            .cat
            .as_ref()
            .ok_or("Falta el catálogo de fuentes.")?
            .cat();
        let e = self
            .sc
            .cajas
            .get(i)
            .filter(|e| !e.del)
            .ok_or("Selecciona una línea de texto.")?;
        let texto = e.plain();
        if texto.trim().is_empty()
            || texto.contains(['\r', '\n'])
            || ed::maquetar(e, cat).lines.len() != 1
        {
            return Err("El ajuste requiere una sola línea de texto visible.".into());
        }
        let familia = cat
            .familia(&e.font)
            .ok_or("No se encontró la familia seleccionada.")?;
        let variable = familia.rango_variable(e.it);
        let rango = variable.unwrap_or((1., 1000.));
        let pesos: &[u16] = if variable.is_some() {
            &[]
        } else if (e.it && !familia.pesos_it.is_empty()) || familia.pesos.is_empty() {
            &familia.pesos_it
        } else {
            &familia.pesos
        };
        let [iz, arr, de, ab] = self
            .caja_de(Ref::C(i))
            .ok_or("No se pudo localizar la línea.")?;
        let x = (iz.floor() as usize).min(self.lienzo.w);
        let y = (arr.floor() as usize).min(self.lienzo.h);
        let w = (de.ceil() as usize).min(self.lienzo.w).saturating_sub(x);
        let h = (ab.ceil() as usize).min(self.lienzo.h).saturating_sub(y);
        if w < 2 || h < 2 {
            return Err("La línea queda fuera de la imagen.".into());
        }
        if w * h > 3_000_000 {
            return Err("El recorte es demasiado grande para el ajuste interactivo. Selecciona un texto más corto.".into());
        }
        let refe = cobertura(
            self.lienzo.original(),
            self.lienzo.w,
            [x, y, w, h],
            lienzo::color(&e.fill),
        )?;
        let norma = energia(&refe);
        if norma < 4 * 255 * 255 {
            return Err("No hay suficientes trazos en esta zona del original.".into());
        }
        let info = ImageInfo::new(
            (w as i32, h as i32),
            ColorType::Alpha8,
            AlphaType::Premul,
            None,
        );
        let mut s = surfaces::raster(&info, None, None)
            .ok_or("No se pudo preparar el recorte de prueba.")?;
        s.canvas().translate((-(x as f32), -(y as f32)));
        let mut alfa = vec![0; w * h];
        let mut prueba = e.clone();
        buscar(rango, e.peso(), pesos, |peso| {
            prueba.fijar_peso(peso);
            let maq = ed::maquetar(&prueba, cat);
            if maq.lines.len() != 1 {
                return -1.;
            }
            prueba.bb = maq.caja;
            let cv = s.canvas();
            cv.clear(Color::TRANSPARENT);
            lienzo::pintar_caja(cv, &prueba, cat);
            if !s.read_pixels(&info, &mut alfa, w, (0, 0)) {
                return -1.;
            }
            calidad(&refe, norma, &alfa)
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn contraste_oscuro_claro_y_transparente() {
        for (fondo, tinta, color) in [
            ([255, 255, 255, 255], [0, 0, 0, 255], Color::BLACK),
            ([0, 0, 0, 255], [255, 255, 255, 255], Color::WHITE),
            ([0, 0, 0, 0], [0, 0, 0, 255], Color::BLACK),
        ] {
            let p = [fondo, fondo, tinta, fondo, fondo].concat();
            let r = cobertura(&p, 5, [1, 0, 3, 1], color).unwrap();
            assert_eq!(r, [0, 255, 0]);
            assert_eq!(calidad(&r, energia(&r), &r), 1.);
            assert_eq!(calidad(&r, energia(&r), &[255, 0, 0]), 0.);
        }
    }

    #[test]
    fn centesimas_y_falta_de_detalle() {
        for objetivo in [100., 402., 405.35, 701., 899.99, 900.] {
            let sugerido = buscar((100., 900.), 400., &[400, 700], |p| {
                1. / (1. + (p - objetivo).powi(2))
            })
            .unwrap();
            assert_eq!(sugerido, objetivo);
        }
        assert!(buscar((100., 900.), 700., &[], |_| 0.9).is_err());
        assert!(buscar((900., 100.), 700., &[], |_| 1.).is_err());
        for lado in [550., 550.01] {
            let estimado = buscar((1., 1000.), 400., &[700, 400], |p| {
                if p == lado { 1. } else { 0.2 }
            })
            .unwrap();
            assert_eq!(estimado, lado);
        }
    }

    #[test]
    fn recuperar_peso_de_una_linea_inter_sin_editarla() {
        use recrear_texto::fuentes::{Catalogo, Familia};
        use std::sync::Arc;

        let ruta =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../app/variables/Inter.ttf");
        let bytes = std::fs::read(ruta).unwrap();
        let familia = Familia::de_bytes("Inter", 400, false, &bytes).unwrap();
        assert!(familia.rango_variable(false).is_some());
        let cat = Arc::new(Catalogo {
            familias: vec![Arc::new(familia)],
        });
        for objetivo in [405.35, 701.] {
            let mut e = ed::Caja::nueva(24., 110., "Inter", 400, 96., "#000000", 0., "Arcos 27");
            e.fijar_peso(objetivo);
            e.bb = ed::maquetar(&e, &cat).caja;
            let mut sc = ed::EscenaDoc {
                w: 530.,
                h: 145.,
                background: "#FFFFFF".into(),
                piezas: vec![],
                cajas: vec![e],
                doc: None,
                orig: None,
                masc: Default::default(),
                pend: vec![],
                n_fondo: 0,
                prob_texto: None,
            };
            let (_, _, rgba) = ed::pintar(&sc, &cat, 1.);
            let e = &mut sc.cajas[0];
            e.fijar_peso(400.);
            e.bb = ed::maquetar(e, &cat).caja;
            let est = Estudio::nuevo(sc, Arc::new(rgba), Some(cat.clone()));
            let peso = est.sugerir_peso(0).unwrap();
            // Una cuadrícula de píxeles puede dar la misma cobertura a pesos vecinos.
            assert!(
                (peso - objetivo).abs() < 0.5,
                "{objetivo} se estimó en {peso}"
            );
            assert_eq!(est.sc.cajas[0].peso(), 400.);
            assert!(est.hist.is_empty());
        }
    }
}
