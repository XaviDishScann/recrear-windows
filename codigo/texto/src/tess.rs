//! Tesseract 5 por su API de C. Lo que da es lo mismo que el `GetJSONText` de tesseract.js que usa la app web:
//! bloques → párrafos → líneas (caja, confianza, línea base) → palabras (texto, confianza, caja) → letras (texto, caja).
use std::ffi::{c_char, c_float, c_int, c_void, CStr, CString};
use std::sync::Once;

use tesseract_rs as _; // compila o enlaza libtesseract y leptonica

unsafe extern "C" {
    fn TessBaseAPICreate() -> *mut c_void;
    fn TessBaseAPIDelete(h: *mut c_void);
    fn TessBaseAPIInit2(h: *mut c_void, datapath: *const c_char, language: *const c_char, oem: c_int) -> c_int;
    fn TessBaseAPISetPageSegMode(h: *mut c_void, mode: c_int);
    fn TessBaseAPISetImage(h: *mut c_void, data: *const u8, w: c_int, hh: c_int, bpp: c_int, bpl: c_int);
    fn TessBaseAPIRecognize(h: *mut c_void, monitor: *mut c_void) -> c_int;
    fn TessBaseAPIClear(h: *mut c_void);
    fn TessBaseAPISetVariable(h: *mut c_void, name: *const c_char, value: *const c_char) -> c_int;
    fn TessBaseAPIGetIterator(h: *mut c_void) -> *mut c_void;
    fn TessResultIteratorDelete(it: *mut c_void);
    fn TessResultIteratorGetPageIterator(it: *mut c_void) -> *mut c_void;
    fn TessResultIteratorNext(it: *mut c_void, level: c_int) -> c_int;
    fn TessResultIteratorGetUTF8Text(it: *mut c_void, level: c_int) -> *mut c_char;
    fn TessResultIteratorConfidence(it: *mut c_void, level: c_int) -> c_float;
    fn TessPageIteratorBegin(it: *mut c_void);
    fn TessPageIteratorIsAtBeginningOf(it: *mut c_void, level: c_int) -> c_int;
    fn TessPageIteratorBoundingBox(it: *mut c_void, level: c_int, l: *mut c_int, t: *mut c_int, r: *mut c_int, b: *mut c_int) -> c_int;
    fn TessPageIteratorBaseline(it: *mut c_void, level: c_int, x1: *mut c_int, y1: *mut c_int, x2: *mut c_int, y2: *mut c_int) -> c_int;
    fn TessDeleteText(t: *const c_char);
    fn TessVersion() -> *const c_char;
}

const RIL_BLOCK: c_int = 0;
const RIL_PARA: c_int = 1;
const RIL_TEXTLINE: c_int = 2;
const RIL_WORD: c_int = 3;
const RIL_SYMBOL: c_int = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Caja { pub x0: f64, pub y0: f64, pub x1: f64, pub y1: f64 }
#[derive(Clone, Debug, Default)]
pub struct Letra { pub text: String, pub bbox: Caja }
#[derive(Clone, Debug, Default)]
pub struct Palabra { pub text: String, pub confidence: f64, pub bbox: Caja, pub symbols: Vec<Letra> }
#[derive(Clone, Debug, Default)]
pub struct Linea { pub confidence: f64, pub bbox: Caja, pub baseline: Caja, pub words: Vec<Palabra> }
#[derive(Clone, Debug, Default)]
pub struct Parrafo { pub lines: Vec<Linea> }
#[derive(Clone, Debug, Default)]
pub struct Bloque { pub paragraphs: Vec<Parrafo> }

pub fn version() -> String { unsafe { CStr::from_ptr(TessVersion()).to_string_lossy().into_owned() } }

/// Un lector con español e inglés (LSTM, como la app web: `Init(null, 'spa+eng', 1)`). No es de varios hilos: uno por hilo.
pub struct Lector { h: *mut c_void }
unsafe impl Send for Lector {}

static AVISOS: Once = Once::new();

/// Tesseract abre los idiomas con rutas de C (fopen). En Windows el CRT las lee en la página de códigos antigua (1252),
/// así que una carpeta con «ñ», tildes u otro alfabeto (C:\Users\José\…, donde se instala la app) no se encontraba.
/// Con LC_CTYPE en UTF-8 el CRT (UCRT, Windows 10 1803 o posterior) las lee como UTF-8, que es lo que le pasamos. Solo se
/// toca LC_CTYPE: los números (LC_NUMERIC) siguen en «C», como necesita Tesseract. El .exe además lleva un manifiesto con
/// la página de códigos UTF-8 (codigo/app/build.rs).
fn rutas_utf8() {
    #[cfg(windows)]
    {
        unsafe extern "C" { fn setlocale(category: c_int, locale: *const c_char) -> *mut c_char; }
        const LC_CTYPE: c_int = 2; // MSVC: LC_ALL 0, LC_COLLATE 1, LC_CTYPE 2
        unsafe { setlocale(LC_CTYPE, c".UTF8".as_ptr()); }
    }
}
// el Tesseract del sistema en Linux viene con OpenMP (libgomp), que lee OMP_THREAD_LIMIT al cargarse: las pruebas en Linux
// se lanzan con OMP_THREAD_LIMIT=1 (con varios hilos y la máquina ocupada tarda minutos). El de Windows se compila sin OpenMP.

impl Lector {
    pub fn nuevo(tessdata: &str, langs: &str) -> Result<Lector, String> {
        // un hilo de OpenMP por lector: con varios, Tesseract tarda minutos en vez de un segundo (los hilos se pelean); la app
        // ya reparte el trabajo entre lectores
        AVISOS.call_once(rutas_utf8);
        let h = unsafe { TessBaseAPICreate() };
        if h.is_null() { return Err("Tesseract no arrancó".into()); }
        let (Ok(dp), Ok(lg)) = (CString::new(tessdata), CString::new(langs)) else { unsafe { TessBaseAPIDelete(h) }; return Err("La carpeta de los idiomas tiene un carácter nulo en el nombre.".into()) };
        let r = unsafe { TessBaseAPIInit2(h, dp.as_ptr(), lg.as_ptr(), 1) };
        if r != 0 { unsafe { TessBaseAPIDelete(h) }; return Err(format!("Tesseract no arrancó ({r}): faltan los idiomas en {tessdata}")); }
        // sin avisos por la consola (lo de la resolución estimada)
        let (k, v) = (CString::new("debug_file").unwrap(), CString::new(if cfg!(windows) { "NUL" } else { "/dev/null" }).unwrap());
        unsafe { TessBaseAPISetVariable(h, k.as_ptr(), v.as_ptr()) };
        // para probar ajustes de Tesseract sin recompilar: RECREAR_TESS_VARS="nombre=valor,nombre=valor"
        if let Ok(vs) = std::env::var("RECREAR_TESS_VARS") { for kv in vs.split(',') { if let Some((a, b)) = kv.split_once('=') {
            let (k, v) = (CString::new(a.trim()).unwrap(), CString::new(b.trim()).unwrap()); unsafe { TessBaseAPISetVariable(h, k.as_ptr(), v.as_ptr()) }; } } }
        Ok(Lector { h })
    }
    /// Lee una imagen RGBA (como el PNG del lienzo que lee la app web) con el modo de página `psm` (3 o 11).
    pub fn leer(&mut self, rgba: &[u8], w: usize, hh: usize, psm: i32) -> Vec<Bloque> {
        let mut out: Vec<Bloque> = Vec::new();
        if w == 0 || hh == 0 { return out; }
        unsafe {
            TessBaseAPISetPageSegMode(self.h, psm);
            TessBaseAPISetImage(self.h, rgba.as_ptr(), w as c_int, hh as c_int, 4, (w * 4) as c_int);
            if TessBaseAPIRecognize(self.h, std::ptr::null_mut()) != 0 { TessBaseAPIClear(self.h); return out; }
            let ri = TessBaseAPIGetIterator(self.h);
            if ri.is_null() { TessBaseAPIClear(self.h); return out; }
            let pi = TessResultIteratorGetPageIterator(ri);
            TessPageIteratorBegin(pi);
            let caja = |lv: c_int| -> Option<Caja> { let (mut l, mut t, mut r, mut b) = (0, 0, 0, 0); if TessPageIteratorBoundingBox(pi, lv, &mut l, &mut t, &mut r, &mut b) != 0 { Some(Caja { x0: l as f64, y0: t as f64, x1: r as f64, y1: b as f64 }) } else { None } };
            let texto = |lv: c_int| -> String { let p = TessResultIteratorGetUTF8Text(ri, lv); if p.is_null() { return String::new(); } let s = CStr::from_ptr(p).to_string_lossy().into_owned(); TessDeleteText(p); s };
            loop {
                // una página vacía: sin caja de bloque no hay nada que leer
                let Some(_) = caja(RIL_BLOCK) else { break };
                if TessPageIteratorIsAtBeginningOf(pi, RIL_BLOCK) != 0 || out.is_empty() { out.push(Bloque::default()); }
                let b = out.last_mut().unwrap();
                if TessPageIteratorIsAtBeginningOf(pi, RIL_PARA) != 0 || b.paragraphs.is_empty() { b.paragraphs.push(Parrafo::default()); }
                let p = b.paragraphs.last_mut().unwrap();
                if TessPageIteratorIsAtBeginningOf(pi, RIL_TEXTLINE) != 0 || p.lines.is_empty() {
                    let (mut x1, mut y1, mut x2, mut y2) = (0, 0, 0, 0);
                    TessPageIteratorBaseline(pi, RIL_TEXTLINE, &mut x1, &mut y1, &mut x2, &mut y2);
                    p.lines.push(Linea { confidence: TessResultIteratorConfidence(ri, RIL_TEXTLINE) as f64, bbox: caja(RIL_TEXTLINE).unwrap_or_default(),
                        baseline: Caja { x0: x1 as f64, y0: y1 as f64, x1: x2 as f64, y1: y2 as f64 }, words: Vec::new() });
                }
                let l = p.lines.last_mut().unwrap();
                if TessPageIteratorIsAtBeginningOf(pi, RIL_WORD) != 0 || l.words.is_empty() {
                    l.words.push(Palabra { text: texto(RIL_WORD), confidence: TessResultIteratorConfidence(ri, RIL_WORD) as f64, bbox: caja(RIL_WORD).unwrap_or_default(), symbols: Vec::new() });
                }
                let wd = l.words.last_mut().unwrap();
                if let Some(bb) = caja(RIL_SYMBOL) { wd.symbols.push(Letra { text: texto(RIL_SYMBOL), bbox: bb }); }
                if TessResultIteratorNext(ri, RIL_SYMBOL) == 0 { break; }
            }
            TessResultIteratorDelete(ri);
            TessBaseAPIClear(self.h);
        }
        out
    }
}
impl Drop for Lector { fn drop(&mut self) { unsafe { TessBaseAPIDelete(self.h) } } }
