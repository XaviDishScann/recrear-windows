//! --autoprueba IMAGEN CARPETA --grosor. Usa la primera línea leída en la imagen.
use super::{App, png};
use recrear_estudio::{Estilo, Ref};
use std::path::Path;

pub(super) fn ejecutar(app: &mut App, dir: &Path) -> Result<(), String> {
    app.abrir_estudio();
    let est = app.estudio_mut().ok_or("No se pudo abrir el Estudio.")?;
    let i = est
        .sc
        .cajas
        .iter()
        .position(|e| !e.del && !e.plain().trim().is_empty())
        .ok_or("Falta una línea para la prueba de grosor.")?;
    est.sel = vec![Ref::C(i)];
    let fu = est.cat.clone().ok_or("Faltan las fuentes.")?;
    let cat = fu.cat();
    let inter = cat.familia("Inter").ok_or("Falta Inter.")?;
    if inter.datos_variable(false).is_none() || inter.datos_variable(true).is_none() {
        return Err("Faltan los archivos variables de Inter.".into());
    }
    let estimado = est.sugerir_peso(i)?;
    let mut datos = format!(
        "Estimación sobre la primera línea en {} = {estimado:.2}\n",
        est.sc.cajas[i].font
    );
    let mut medidas = String::from("familia,peso,editable_rgb,curvas_rgb,maximo_curvas\n");
    let mut anterior: Option<Vec<u8>> = None;
    for peso in [400.0, 402.0, 405.0, 405.35, 700.0, 701.0] {
        est.estilo(&Estilo {
            font: Some("Inter".into()),
            peso: Some(peso),
            it: Some(false),
            ..Default::default()
        });
        let (d, a, b) = est.comprobar();
        if d != 0 || a != b || est.sc.cajas[i].peso() != peso {
            return Err(format!(
                "Error de repintado a {peso}, diferencias {d}, {a}, {b}."
            ));
        }
        comparar_salidas(est, dir, &mut medidas, "Inter", peso)?;
        let l = &est.lienzo;
        if let Some(prev) = &anterior {
            let dif = prev
                .chunks_exact(4)
                .zip(l.px.chunks_exact(4))
                .filter(|(a, b)| a != b)
                .count();
            datos.push_str(&format!(
                "Inter {peso} = {dif} píxeles distintos del paso anterior\n"
            ));
            if dif == 0 && peso != 405.35 {
                return Err(format!("No cambió el dibujo a {peso}."));
            }
        }
        png(&dir.join(format!("Inter-{peso}.png")), l.w, l.h, &l.px).map_err(|e| e.to_string())?;
        anterior = Some(l.px.clone());
    }
    for peso in [395., 405.] {
        est.estilo(&Estilo {
            font: Some("Lato".into()),
            peso: Some(peso),
            ..Default::default()
        });
        let (d, a, b) = est.comprobar();
        if d != 0 || a != b || est.sc.cajas[i].peso() != peso {
            return Err(format!("Error de repintado con Lato a {peso}."));
        }
        comparar_salidas(est, dir, &mut medidas, "Lato", peso)?;
        let cara =
            recrear_texto::editable::cara_caja(cat, &est.sc.cajas[i]).ok_or("Falta Lato.")?;
        if cara.ajuste_em() * (peso - 400.) <= 0.0 {
            return Err("El ajuste estático no se aplicó.".into());
        }
        let svg = recrear_estudio::svg::svg(est);
        std::fs::write(dir.join(format!("Lato-{peso}.svg")), svg).map_err(|e| e.to_string())?;
    }
    est.estilo(&Estilo {
        font: Some("Inter".into()),
        peso: Some(405.35),
        ..Default::default()
    });
    if !est.deshacer()
        || est.sc.cajas[i].font != "Lato"
        || !est.rehacer()
        || est.sc.cajas[i].peso() != 405.35
    {
        return Err("El historial perdió el peso personalizado.".into());
    }
    est.sel = vec![Ref::C(i)];
    let svg = recrear_estudio::svg::svg(est);
    if !svg.contains("font-weight=\"405.35\"")
        || !svg.contains("font-variation-settings:'wght' 405.35")
        || !svg.contains("font-family:'Recrear VF Inter'")
    {
        return Err("El SVG perdió el peso o la fuente incrustada.".into());
    }
    std::fs::write(dir.join("Inter-405.35.svg"), svg).map_err(|e| e.to_string())?;
    let instaladas = cat.familias.iter().filter(|f| f.instalada()).count();
    datos.push_str(&format!("{instaladas} familias del sistema en Estudio\n"));
    for nombre in [
        "Bahnschrift",
        "Cascadia Mono",
        "Segoe UI",
        "Sitka Banner",
        "Candara Light",
        "Arial",
    ] {
        let Some(f) = cat.familia(nombre).filter(|f| f.instalada()) else {
            continue;
        };
        let mut previo: Option<Vec<u8>> = None;
        for p in [700., 701., 400., 402., 405., 405.35] {
            est.estilo(&Estilo {
                font: Some(nombre.into()),
                it: Some(false),
                peso: Some(p),
                ..Default::default()
            });
            let (d, a, b) = est.comprobar();
            if d != 0 || a != b || est.sc.cajas[i].peso() != p {
                return Err(format!("Error de repintado con {nombre} a {p}."));
            }
            comparar_salidas(est, dir, &mut medidas, nombre, p)?;
            let px = &est.lienzo.px;
            if let Some(v) = previo.as_ref() {
                let n = px
                    .chunks_exact(4)
                    .zip(v.chunks_exact(4))
                    .filter(|(a, b)| a != b)
                    .count();
                datos.push_str(&format!(
                    "{nombre} {p} = {n} píxeles distintos del paso anterior\n"
                ));
            }
            previo = Some(px.clone());
            if p == 701. && f.rango_variable(false).is_some_and(|(_, max)| max == 700.) {
                let svg = recrear_estudio::svg::svg(est);
                if !svg.contains("font-variation-settings:'wght' 700;")
                    || !svg.contains("data-recrear-peso=\"701\"")
                    || !svg.contains("stroke-width=")
                {
                    return Err(format!(
                        "El SVG perdió el ajuste fuera del eje en {nombre}."
                    ));
                }
            }
        }
    }
    std::fs::write(dir.join("tipografia.csv"), medidas).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("grosor.txt"), datos).map_err(|e| e.to_string())?;
    Ok(())
}

/// Comparar cada salida contra el lienzo de esa edición, nunca contra el texto anterior.
fn comparar_salidas(
    est: &recrear_estudio::Estudio,
    dir: &Path,
    medidas: &mut String,
    familia: &str,
    peso: f64,
) -> Result<(), String> {
    use recrear_app::trabajo::pintar_con_resvg;
    let l = &est.lienzo;
    let svg = recrear_estudio::svg::svg(est);
    let curvas = recrear_estudio::svg::svg_curvas(est)?;
    if curvas.contains("<text ") || curvas.contains("@font-face") || curvas.contains("<image ") {
        return Err(format!(
            "La copia de {familia} en curvas conserva texto, fuentes o imágenes."
        ));
    }
    let medir = |s: &str| -> Result<(usize, u8), String> {
        let px = pintar_con_resvg(s.as_bytes(), l.w as u32, l.h as u32)?;
        if px.len() != l.px.len() {
            return Err("Tamaño inesperado al leer el SVG.".into());
        }
        let mut n = 0;
        let mut max = 0;
        for (a, b) in px.chunks_exact(4).zip(l.px.chunks_exact(4)) {
            if a[..3] != b[..3] {
                n += 1;
            }
            for i in 0..3 {
                max = max.max(a[i].abs_diff(b[i]));
            }
        }
        Ok((n, max))
    };
    let (texto, _) = medir(&svg)?;
    let (n, max) = medir(&curvas)?;
    medidas.push_str(&format!("{familia},{peso},{texto},{n},{max}\n"));
    if familia == "Inter" && peso == 405.35 {
        std::fs::write(dir.join("Inter-405.35-curvas.svg"), curvas).map_err(|e| e.to_string())?;
    }
    Ok(())
}
