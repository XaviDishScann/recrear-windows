//! Muestras públicas de WhatFontIs. No comparte cliente ni cuerpo con el reconocimiento.
use super::{Candidata, LIMITE, sin_red};
use reqwest::{Url, blocking::Client, header, redirect::Policy};
use std::{
    io::{Cursor, Read},
    thread,
    time::{Duration, Instant},
};

const MAX_BYTES: usize = 1024 * 1024;
const MAX_PIXELES: u32 = 1_000_000;
const POR_PETICION: Duration = Duration::from_secs(6);
const POR_LISTA: Duration = Duration::from_secs(18);

/// Exigir la forma original antes de que el analizador normalice rutas, puertos o usuario.
pub(super) fn validar_url(s: &str) -> Option<Url> {
    if s.len() > 512 {
        return None;
    }
    let (host, ruta) = s.strip_prefix("https://")?.split_once('/')?;
    if !matches!(
        host,
        "d1ly52g9wjvbd2.cloudfront.net" | "www.whatfontis.com" | "whatfontis.com"
    ) {
        return None;
    }
    // Formato de los directorios del catálogo, p. ej. /img16/A/B/NMY_Abril-FatfaceA.png.
    let mut partes = ruta.split('/');
    let version = partes.next()?.strip_prefix("img")?;
    let letra = |p: &str| p.len() == 1 && p.as_bytes()[0].is_ascii_alphanumeric();
    if !(1..=2).contains(&version.len())
        || !version.bytes().all(|b| b.is_ascii_digit())
        || !letra(partes.next()?)
        || !letra(partes.next()?)
    {
        return None;
    }
    let nombre = partes.next()?.strip_suffix(".png")?;
    if partes.next().is_some()
        || nombre.is_empty()
        || nombre.starts_with('.')
        || nombre.ends_with('.')
        || nombre.contains("..")
        || !nombre
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b))
    {
        return None;
    }
    let url = Url::parse(s).ok()?;
    (url.as_str() == s).then_some(url)
}

fn validar_png(datos: &[u8]) -> Option<()> {
    if datos.len() > MAX_BYTES || !datos.ends_with(b"\0\0\0\0IEND\xaeB\x60\x82") {
        return None;
    }
    let mut dec = png::Decoder::new_with_limits(
        Cursor::new(datos),
        png::Limits {
            bytes: 8 * MAX_BYTES,
        },
    );
    dec.set_ignore_iccp_chunk(true);
    dec.set_ignore_text_chunk(true);
    let h = dec.read_header_info().ok()?;
    if !(8..=4096).contains(&h.width)
        || !(8..=1024).contains(&h.height)
        || h.width.checked_mul(h.height)? > MAX_PIXELES
        || h.bit_depth == png::BitDepth::Sixteen
    {
        return None;
    }
    let mut lector = dec.read_info().ok()?;
    let n = lector.output_buffer_size()?;
    if lector.info().animation_control.is_some() || n > 4 * MAX_PIXELES as usize {
        return None;
    }
    // Verificar también IDAT e IEND antes de entregar los bytes a la interfaz.
    lector.next_frame(&mut vec![0; n]).ok()?;
    lector.finish().ok()?;
    Some(())
}

fn obtener(cli: &Client, url: Url, fin: Instant) -> Option<Vec<u8>> {
    let tiempo = fin
        .saturating_duration_since(Instant::now())
        .min(POR_PETICION);
    if sin_red() || tiempo.is_zero() {
        return None;
    }
    let respuesta = cli
        .get(url)
        .header(header::ACCEPT, "image/png")
        .header(header::ACCEPT_ENCODING, "identity")
        .timeout(tiempo)
        .send()
        .ok()?;
    let tipo = respuesta
        .headers()
        .get(header::CONTENT_TYPE)?
        .to_str()
        .ok()?
        .split(';')
        .next()?;
    if respuesta.status() != reqwest::StatusCode::OK
        || !tipo.trim().eq_ignore_ascii_case("image/png")
        || respuesta
            .headers()
            .get(header::CONTENT_ENCODING)
            .is_some_and(|v| !v.as_bytes().eq_ignore_ascii_case(b"identity"))
        || respuesta
            .content_length()
            .is_some_and(|n| n > MAX_BYTES as u64)
    {
        return None;
    }
    let mut bytes = Vec::new();
    respuesta
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    validar_png(&bytes)?;
    Some(bytes)
}

/// Operación bloqueante para un hilo de trabajo. Hasta tres GET en paralelo por ficha.
/// El consumidor recibe una ficha cada vez en orden, incluso si faltan las tres imágenes.
/// Devolver false detiene el recorrido antes de iniciar la ficha siguiente.
pub fn descargar_muestras(
    lista: &[Candidata],
    mut recibir: impl FnMut(usize, [Option<Vec<u8>>; 3]) -> bool,
) {
    let fin = Instant::now() + POR_LISTA;
    let cliente = if sin_red()
        || lista
            .iter()
            .take(LIMITE)
            .all(|c| c.muestras.iter().all(Option::is_none))
    {
        None
    } else {
        Client::builder()
            .https_only(true)
            .no_proxy()
            .referer(false)
            .redirect(Policy::none())
            .retry(reqwest::retry::never())
            .timeout(POR_PETICION)
            .connect_timeout(Duration::from_secs(3))
            .build()
            .ok()
    };
    for (i, c) in lista.iter().enumerate() {
        let muestras = thread::scope(|scope| {
            let tareas = c.muestras.each_ref().map(|s| {
                let cli = cliente.as_ref()?;
                if i >= LIMITE || sin_red() || Instant::now() >= fin {
                    return None;
                }
                // Candidata es pública y puede proceder de otra fuente.
                let url = validar_url(s.as_deref()?)?;
                thread::Builder::new()
                    .spawn_scoped(scope, move || obtener(cli, url, fin))
                    .ok()
            });
            tareas.map(|t| t?.join().ok().flatten())
        });
        if !recibir(i, muestras) {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identificar::resultados;

    const EJEMPLO: &str = "https://d1ly52g9wjvbd2.cloudfront.net/img16/A/B/NMY_Abril-FatfaceA.png";

    #[test]
    fn api_conserva_orden_y_descarta_solo_las_muestras_invalidas() {
        let fichas = br#"[{
            "title":"Abril Fatface","url":"https://www.whatfontis.com/NMY_Abril-Fatface.font",
            "type":"Commercial","image":"https://d1ly52g9wjvbd2.cloudfront.net/img16/A/B/NMY_Abril-FatfaceA.png",
            "image1":"https://www.whatfontis.com/img16/A/B/NMY_Abril-Fatfacea.png",
            "image2":"https://whatfontis.com/img16/A/B/NMY_Abril-Fatface0.png"
        },{
            "title":"Lilatia","url":"https://www.whatfontis.com/CF_Lilatia.font",
            "type":"free","image":true,"image1":"https://other.example/img16/C/F/CF_Lilatiaa.png",
            "image2":"https://whatfontis.com/img16/C/F/CF_Lilatia0.png"
        }]"#;
        let lista = resultados(200, fichas).unwrap();
        assert_eq!(lista.len(), 2);
        assert_eq!(lista[0].muestras[0].as_deref(), Some(EJEMPLO));
        assert!(
            lista[0].muestras[1]
                .as_deref()
                .unwrap()
                .ends_with("Fatfacea.png")
        );
        assert!(
            lista[0].muestras[2]
                .as_deref()
                .unwrap()
                .ends_with("Fatface0.png")
        );
        assert!(lista[1].muestras[0].is_none() && lista[1].muestras[1].is_none());
        assert!(lista[1].muestras[2].is_some());
    }

    #[test]
    fn solo_catalogo_https_sin_normalizacion() {
        for host in [
            "@whatfontis.com",
            "user@whatfontis.com",
            "whatfontis.com:443",
            "whatfontis.com:80",
            "whatfontis.com.example",
            "localhost",
            "127.0.0.1",
            "otro.cloudfront.net",
            "whatfontis.com.",
            "www.whatfontis.com\n",
        ] {
            assert!(validar_url(&format!("https://{host}/img16/A/B/X.png")).is_none());
        }
        for ruta in [
            "img16/A/B/X.png?",
            "img16/A/B/X.png#tag",
            "img16/A/B/X.png?x=1",
            "img16/A/B/../X.png",
            "img16/A/B/%2e%2e.png",
            "img16/A/B/Z%2fX.png",
            "img16/A/B/X.png\\X.png",
            "img16/A/B/.png",
            "img16/A/B/X.svg",
            "img16/A/B/X.png/",
            "api2/A/B/X.png",
            "img16/AA/B/X.png",
            "img16/A/B/X.png\n",
        ] {
            assert!(
                validar_url(&format!("https://whatfontis.com/{ruta}")).is_none(),
                "{ruta}"
            );
        }
        assert!(validar_url(&EJEMPLO.replace("https:", "http:")).is_none());
        assert!(validar_url(&EJEMPLO.replace("Fatface", &"A".repeat(512))).is_none());
    }

    #[test]
    fn sin_muestras_conserva_indices_y_admite_cancelacion_local() {
        let ficha = br#"[{"title":"Prueba","type":"free","url":"https://whatfontis.com/X.font"}]"#;
        let c = resultados(200, ficha).unwrap().pop().unwrap();
        let mut vistos = Vec::new();
        descargar_muestras(&[c.clone(), c.clone(), c], |i, muestras| {
            assert!(muestras.iter().all(Option::is_none));
            vistos.push(i);
            i == 0
        });
        assert_eq!(vistos, [0, 1]);
    }

    #[test]
    fn valida_png_completo_del_proyecto_y_rechaza_truncados() {
        let texto = include_bytes!("../../comprobar/texto.png");
        assert!(validar_png(texto).is_some());
        assert!(validar_png(&texto[..texto.len() - 1]).is_none());
        let mut corrupto = texto.to_vec();
        corrupto[0] = 0;
        assert!(validar_png(&corrupto).is_none());
        assert!(validar_png(b"\x89PNG\r\n\x1a\n").is_none());
        assert!(validar_png(&vec![0; MAX_BYTES + 1]).is_none());
    }
}
