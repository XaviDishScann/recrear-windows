//! Fuentes que Windows mantiene registradas fuera de sus carpetas habituales.
//! Solo se consulta el registro. Los archivos siguen en su ubicación original.
use std::ffi::{OsString, c_void};
use std::os::windows::ffi::OsStringExt;
use std::path::{Component, PathBuf, Prefix};
use std::ptr::{null, null_mut};

type HKey = *mut c_void;
const USUARIO: HKey = -2147483647isize as HKey;
const EQUIPO: HKey = -2147483646isize as HKey;
const KEY_QUERY_VALUE: u32 = 1;
const REG_SZ: u32 = 1;
const REG_EXPAND_SZ: u32 = 2;
const ERROR_MORE_DATA: u32 = 234;

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegOpenKeyExW(
        raiz: HKey,
        ruta: *const u16,
        opciones: u32,
        acceso: u32,
        clave: *mut HKey,
    ) -> u32;
    fn RegCloseKey(clave: HKey) -> u32;
    fn RegEnumValueW(
        clave: HKey,
        indice: u32,
        nombre: *mut u16,
        longitud: *mut u32,
        reservado: *const u32,
        tipo: *mut u32,
        datos: *mut u8,
        bytes: *mut u32,
    ) -> u32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn ExpandEnvironmentStringsW(origen: *const u16, destino: *mut u16, tam: u32) -> u32;
}

struct Clave(HKey);
impl Drop for Clave {
    fn drop(&mut self) {
        // Únicamente se envuelven claves abiertas con éxito por RegOpenKeyExW.
        unsafe {
            RegCloseKey(self.0);
        }
    }
}

fn ruta(valor: &[u16], tipo: u32) -> Option<PathBuf> {
    if valor.last() != Some(&0) {
        return None;
    }
    let mut expandido;
    let valor = if tipo == REG_EXPAND_SZ {
        expandido = vec![0u16; 32768];
        // El llamante reserva y escribe el terminador aunque el registro lo omita.
        let n = unsafe {
            ExpandEnvironmentStringsW(
                valor.as_ptr(),
                expandido.as_mut_ptr(),
                expandido.len() as u32,
            )
        } as usize;
        if n == 0 || n > expandido.len() {
            return None;
        }
        &expandido[..n]
    } else if tipo == REG_SZ {
        valor
    } else {
        return None;
    };
    let fin = valor.iter().position(|&c| c == 0)?;
    let p = PathBuf::from(OsString::from_wide(&valor[..fin]));
    // Un nombre suelto ya se busca en Fonts. No resolverlo contra el directorio
    // de trabajo ni consultar rutas UNC o dispositivos.
    let Component::Prefix(prefijo) = p.components().next()? else {
        return None;
    };
    if !p.is_absolute() || !matches!(prefijo.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)) {
        return None;
    }
    matches!(
        p.extension()?.to_str()?.to_ascii_lowercase().as_str(),
        "ttf" | "otf" | "ttc" | "otc"
    )
    .then_some(p)
}

fn consultar(raiz: HKey, archivos: &mut Vec<PathBuf>) {
    let subclave: Vec<u16> = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Fonts\0"
        .encode_utf16()
        .collect();
    let mut h = null_mut();
    if unsafe { RegOpenKeyExW(raiz, subclave.as_ptr(), 0, KEY_QUERY_VALUE, &mut h) } != 0 {
        return;
    }
    let clave = Clave(h);
    let mut nombre = vec![0u16; 16384];
    let mut datos = vec![0u16; 32769];
    for indice in 0..u32::MAX {
        let mut largo = nombre.len() as u32;
        let mut bytes = ((datos.len() - 1) * 2) as u32;
        let mut tipo = 0;
        // Los tamaños que pide Windows se expresan en caracteres para el nombre
        // y en bytes para el valor. Se deja una posición libre para el NUL.
        match unsafe {
            RegEnumValueW(
                clave.0,
                indice,
                nombre.as_mut_ptr(),
                &mut largo,
                null(),
                &mut tipo,
                datos.as_mut_ptr().cast(),
                &mut bytes,
            )
        } {
            0 => {}
            ERROR_MORE_DATA => continue,
            _ => break,
        }
        if bytes % 2 != 0 {
            continue;
        }
        let n = bytes as usize / 2;
        datos[n] = 0;
        if let Some(ruta) = ruta(&datos[..=n], tipo) {
            archivos.push(ruta);
        }
    }
}

pub(super) fn archivos() -> Vec<PathBuf> {
    let normales: Vec<_> = super::carpetas_sistema()
        .iter()
        .filter_map(|p| p.canonicalize().ok())
        .collect();
    let mut rutas = Vec::new();
    consultar(USUARIO, &mut rutas);
    consultar(EQUIPO, &mut rutas);
    let mut extras: Vec<_> = rutas
        .into_iter()
        .filter_map(|p| p.canonicalize().ok())
        .filter(|p| !normales.iter().any(|dir| p.starts_with(dir)) && p.is_file())
        .collect();
    extras.sort();
    extras.dedup();
    extras
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn valor(s: &str, tipo: u32) -> Option<PathBuf> {
        ruta(&s.encode_utf16().chain([0]).collect::<Vec<_>>(), tipo)
    }

    #[test]
    fn rutas_de_fuentes_locales() {
        for ext in ["TTF", "otf", "ttc", "OTC"] {
            let p = format!(r"D:\Diseño\Edición Ⅻ.{ext}");
            assert_eq!(valor(&p, REG_SZ), Some(PathBuf::from(p)));
        }
        for p in [
            "Arial.ttf",
            r"D:fuente.otf",
            r"\\equipo\carpeta\ejemplo.ttf",
            r"C:\ejemplo.fon",
        ] {
            assert_eq!(valor(p, REG_SZ), None);
        }
        assert_eq!(valor(r"C:\ejemplo.ttf", 3), None);
        let windir = std::env::var_os("WINDIR").unwrap();
        assert_eq!(
            valor(r"%WINDIR%\Fonts\fuente.ttf", REG_EXPAND_SZ),
            Some(PathBuf::from(windir).join(r"Fonts\fuente.ttf"))
        );
    }

    #[test]
    fn registro_solo_aporta_archivos_externos() {
        let rutas = archivos();
        assert!(rutas.windows(2).all(|par| par[0] < par[1]));
        for p in rutas {
            assert!(p.is_file());
            for d in super::super::carpetas_sistema() {
                if let Ok(dir) = d.canonicalize() {
                    assert!(!p.starts_with(dir));
                }
            }
        }
    }
}
