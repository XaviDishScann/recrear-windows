//! WhatFontIs API 2.2. Solo se llama desde la confirmación de la ventana de recorte.
//! No se adjuntan el archivo original, su ruta, el OCR, ni las fuentes locales.
//! https://www.whatfontis.com/API-identify-fonts-from-image.html
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::{Url, blocking::Client, redirect::Policy};
use serde_json::Value;
#[cfg(test)]
use serde_json::json;
use std::{io::Read, time::Duration};

const API: &str = "https://www.whatfontis.com/api2/";
const MAX_PNG: usize = 5_000_000;
const MAX_JSON: u64 = 256 * 1024;
const LIMITE: usize = 10;

#[derive(Clone, Debug)]
pub struct Candidata {
    pub nombre: String,
    pub url: String,
    pub licencia: String,
    pub sitio: String,
}

/// Píxeles en coordenadas de la página, extremos derechos e inferiores excluidos.
/// Rechaza las regiones inválidas en lugar de modificar el recorte aprobado.
pub fn recortar(rgba: &[u8], w: usize, h: usize, [x, y, ancho, alto]: [usize; 4]) -> Result<Vec<u8>, String> {
    if w.checked_mul(h).and_then(|n| n.checked_mul(4)) != Some(rgba.len())
        || x.checked_add(ancho).is_none_or(|b| b > w)
        || y.checked_add(alto).is_none_or(|b| b > h)
        || ancho == 0 || alto == 0 {
        return Err("Selecciona una región dentro de la página.".into());
    }
    if ancho * alto > 4_000_000 {
        return Err("Reduce el recorte a un máximo de cuatro millones de píxeles.".into());
    }
    let mut muestra = Vec::with_capacity(4 * ancho * alto);
    for fila in y..y + alto {
        let k = 4 * (fila * w + x);
        muestra.extend_from_slice(&rgba[k..k + 4 * ancho]);
    }
    let png = crate::trabajo::png_rgba(ancho, alto, &muestra)?;
    if png.len() > MAX_PNG { return Err("El recorte supera los 5 MB. Selecciona menos letras.".into()); }
    Ok(png)
}

fn datos(clave: &str, png: &[u8]) -> Result<Vec<u8>, String> {
    let clave = clave.trim();
    if clave.is_empty() || clave.len() > 512 || clave.chars().any(char::is_control) {
        return Err("Revisa la clave de WhatFontIs.".into());
    }
    if !png.starts_with(b"\x89PNG\r\n\x1a\n") || png.len() > MAX_PNG {
        return Err("Se requiere un recorte PNG de hasta 5 MB.".into());
    }
    // El plan de API y la licencia de cada fuente son independientes.
    // El ejemplo oficial de API 2.2 usa un formulario en el cuerpo del POST.
    // Escapar también +, / y = de Base64. La URL nunca contiene la clave.
    let mut formulario = form_urlencoded::Serializer::new(String::new());
    formulario.append_pair("API_KEY", clave)
        .append_pair("IMAGEBASE64", "1")
        .append_pair("urlimagebase64", &STANDARD.encode(png))
        .append_pair("NOTTEXTBOXSDETECTION", "1")
        .append_pair("FREEFONTS", "0")
        .append_pair("limit", &LIMITE.to_string())
        .append_pair("mode", "pro");
    Ok(formulario.finish().into_bytes())
}

fn texto(v: &Value, campo: &str) -> Option<String> {
    let s = v.get(campo)?.as_str()?.trim();
    if s.is_empty() || s.len() > 300 || s.chars().any(char::is_control) { return None; }
    Some(s.to_owned())
}

/// No descargamos imágenes ni abrimos automáticamente enlaces de la respuesta.
fn candidata(v: &Value) -> Option<Candidata> {
    let url = Url::parse(v.get("url")?.as_str()?).ok()?;
    if url.scheme() != "https" || !matches!(url.host_str(), Some("www.whatfontis.com" | "whatfontis.com"))
        || url.port().is_some() || !url.username().is_empty() || url.password().is_some()
        || url.query().is_some() || url.fragment().is_some() || !url.path().ends_with(".font")
        || url.as_str().len() > 2048 { return None; }
    let licencia = match v.get("type")?.as_str()?.to_ascii_lowercase().as_str() {
        "commercial" => "Comercial", "free" => "Gratuita", _ => "Consultar licencia",
    };
    Some(Candidata {
        nombre: texto(v, "title")?, url: url.to_string(), licencia: licencia.to_owned(),
        sitio: texto(v, "site").unwrap_or_else(|| "WhatFontIs".into()),
    })
}

fn resultados(estado: u16, cuerpo: &[u8]) -> Result<Vec<Candidata>, String> {
    match estado {
        200 => {}
        401 => return Err("HTTP 401. WhatFontIs no autorizó la consulta.".into()),
        403 => return Err("HTTP 403. Acceso denegado. No confirma que la clave sea incorrecta.".into()),
        409 => return Err("HTTP 409. WhatFontIs no reconoció la clave en la petición.".into()),
        420 => return Err("HTTP 420. La API de WhatFontIs no está disponible.".into()),
        429 => return Err("Se agotó la cuota de WhatFontIs. Inténtalo más tarde.".into()),
        422 => return Err("HTTP 422. WhatFontIs no pudo procesar la imagen o la consulta.".into()),
        _ => return Err(format!("WhatFontIs no completó la consulta (HTTP {estado}).")),
    }
    let Value::Array(lista) = serde_json::from_slice::<Value>(cuerpo)
        .map_err(|_| "Respuesta de WhatFontIs ilegible.")? else {
        return Err("Respuesta inesperada de WhatFontIs.".into());
    };
    let mut res: Vec<Candidata> = Vec::new();
    for c in lista.iter().filter_map(candidata) {
        if !res.iter().any(|r| r.url == c.url) { res.push(c); }
        if res.len() == LIMITE { break; }
    }
    if !lista.is_empty() && res.is_empty() { return Err("No se recibieron fichas válidas de WhatFontIs.".into()); }
    Ok(res)
}

/// Desactiva la consulta externa también si el panel ya estaba abierto.
pub fn sin_red() -> bool {
    std::env::var_os("RECREAR_SIN_RED").is_some_and(|v| v != "0")
}

/// Llamada bloqueante en un hilo de trabajo. Una sola petición, sin reintentos ni
/// redirecciones que puedan consumir otra consulta o reenviar la clave y la imagen.
pub fn consultar(clave: &str, png: &[u8]) -> Result<Vec<Candidata>, String> {
    if sin_red() { return Err("El modo local impide enviar recortes a WhatFontIs.".into()); }
    let cuerpo = datos(clave, png)?;
    let cli = Client::builder().https_only(true).redirect(Policy::none())
        .retry(reqwest::retry::never()).timeout(Duration::from_secs(35))
        .connect_timeout(Duration::from_secs(8)).build()
        .map_err(|_| "No se pudo iniciar la conexión HTTPS.")?;
    enviar(&cli, API, cuerpo)
}

fn enviar(cli: &Client, destino: &str, cuerpo: Vec<u8>) -> Result<Vec<Candidata>, String> {
    let resp = cli.post(destino).header("Content-Type", "application/x-www-form-urlencoded").body(cuerpo)
        .send().map_err(|e| if e.is_timeout() { "Se agotó el tiempo de espera." } else { "No se pudo conectar con WhatFontIs." })?;
    let estado = resp.status().as_u16();
    if estado != 200 { return resultados(estado, &[]); }
    let mut buf = Vec::new();
    resp.take(MAX_JSON + 1).read_to_end(&mut buf).map_err(|_| "Respuesta incompleta de WhatFontIs.")?;
    if buf.len() as u64 > MAX_JSON { return Err("Respuesta de WhatFontIs demasiado grande.".into()); }
    resultados(estado, &buf)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    const RESP: &str = r#"[{"type":"Commercial","site":"Tienda","title":"Prueba Bold","url":"https://www.whatfontis.com/ABC_Prueba-Bold.font"},{"type":"Free","title":"Ejemplo","url":"https://www.whatfontis.com/Ejemplo.font"}]"#;

    #[test]
    fn envia_solo_el_rectangulo_confirmado_y_acepta_comerciales() {
        let px: Vec<u8> = (0..80).collect();
        let png = recortar(&px, 5, 4, [1, 1, 3, 2]).unwrap();
        let imagen = image::load_from_memory(&png).unwrap().into_rgba8();
        assert_eq!(imagen.dimensions(), (3, 2));
        assert_eq!(imagen.as_raw(), &[&px[24..36], &px[44..56]].concat());
        let peticion = datos("  clave+de/prueba=&  ", &png).unwrap();
        let servidor = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let destino = format!("http://{}/api2/", servidor.local_addr().unwrap());
        let hilo = std::thread::spawn(move || {
            let (socket, _) = servidor.accept().unwrap();
            socket.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            let mut lector = BufReader::new(socket);
            let mut n = None;
            let mut formulario = false;
            for l in lector.by_ref().lines() {
                let l = l.unwrap().to_ascii_lowercase();
                if l.is_empty() { break; }
                if l == "content-type: application/x-www-form-urlencoded" { formulario = true; }
                assert!(!l.contains("clave"));
                if let Some(t) = l.strip_prefix("content-length: ") { n = t.parse::<usize>().ok(); }
            }
            let mut bytes = vec![0; n.unwrap()];
            lector.read_exact(&mut bytes).unwrap();
            assert!(formulario);
            let v: std::collections::HashMap<_,_> = form_urlencoded::parse(&bytes).collect();
            assert_eq!(v.len(), 7);
            assert_eq!(v["API_KEY"], "clave+de/prueba=&");
            assert_eq!(v["FREEFONTS"], "0");
            assert_eq!(v["IMAGEBASE64"], "1");
            assert_eq!(v["mode"], "pro");
            assert_eq!(STANDARD.decode(v["urlimagebase64"].as_bytes()).unwrap(), png);
            write!(lector.get_mut(), "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", RESP.len(), RESP).unwrap();
        });
        let cli = Client::builder().no_proxy().timeout(Duration::from_secs(8)).build().unwrap();
        let v = enviar(&cli, &destino, peticion).unwrap();
        hilo.join().unwrap();
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].licencia, "Comercial");
        assert_eq!(v[1].licencia, "Gratuita");
    }

    #[test]
    fn evita_falsos_resultados_y_enlaces_ajenos() {
        assert!(resultados(200, b"[]").unwrap().is_empty());
        for url in ["file:///x.font","http://whatfontis.com/x.font","https://whatfontis.com.example.org/x.font","https://www.whatfontis.com@otro.net/x.font","https://www.whatfontis.com/redirect?x=a.font"] {
            let r = json!([{"url":url,"title":"x","type":"Free"}]).to_string();
            assert!(resultados(200, r.as_bytes()).is_err());
        }
        for estado in [200, 301, 403, 409, 422, 429, 503] {
            assert!(!resultados(estado, b"privado").unwrap_err().contains("privado"));
        }
    }

    #[test]
    fn rechaza_regiones_invalidas_antes_de_consultar() {
        for zona in [[0,0,0,1], [1,0,2,1], [0,1,1,usize::MAX], [usize::MAX,0,1,1]] {
            assert!(recortar(&[0;16], 2, 2, zona).is_err());
        }
        assert!(recortar(&[0;15], 2, 2, [0,0,1,1]).is_err());
        assert!(datos(" ", &[0;16]).is_err());
    }
}
