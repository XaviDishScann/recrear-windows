//! Mide el afinado real sin límite de tiempo. Ver prueba/medir_afinando.py.
//! Los relojes de CPU suman usuario y sistema. Restamos el hilo de observación,
//! pero no distinguimos cálculos útiles de esperas activas de los trabajadores.
use recrear_nucleo::{
    entrada, nucleo,
    precision::{self, Control, Escena},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    path::PathBuf,
    sync::mpsc,
    time::{Duration, Instant},
};

#[cfg(all(target_os = "linux", target_pointer_width = "64"))]
fn cpu_ns(hilo: bool) -> u64 {
    // Linux de 64 bits, CLOCK_PROCESS_CPUTIME_ID y CLOCK_THREAD_CPUTIME_ID.
    #[repr(C)]
    struct Timespec {
        sec: i64,
        ns: i64,
    }
    unsafe extern "C" {
        fn clock_gettime(id: i32, t: *mut Timespec) -> i32;
    }
    let mut t = Timespec { sec: 0, ns: 0 };
    // SAFETY: timespec con la ABI de la plataforma y memoria válida para la llamada.
    assert_eq!(unsafe { clock_gettime(if hilo { 3 } else { 2 }, &mut t) }, 0);
    (t.sec * 1_000_000_000 + t.ns) as u64
}

#[cfg(windows)]
fn cpu_ns(hilo: bool) -> u64 {
    use std::ffi::c_void;
    type Handle = *mut c_void;
    #[repr(C)]
    #[derive(Default)]
    struct Filetime {
        bajo: u32,
        alto: u32,
    }
    type F = *mut Filetime;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> Handle;
        fn GetCurrentThread() -> Handle;
        fn GetProcessTimes(h: Handle, a: F, b: F, k: F, u: F) -> i32;
        fn GetThreadTimes(h: Handle, a: F, b: F, k: F, u: F) -> i32;
    }
    let (mut a, mut b, mut k, mut u): (Filetime, Filetime, Filetime, Filetime) = Default::default();
    // SAFETY: se pasan los pseudoidentificadores actuales y cuatro FILETIME independientes.
    let ok = unsafe {
        if hilo {
            GetThreadTimes(GetCurrentThread(), &mut a, &mut b, &mut k, &mut u)
        } else {
            GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u)
        }
    };
    assert_ne!(ok, 0);
    let valor = |t: Filetime| ((t.alto as u64) << 32) | t.bajo as u64;
    (valor(k) + valor(u)) * 100
}

#[cfg(not(any(windows, all(target_os = "linux", target_pointer_width = "64"))))]
fn cpu_ns(_: bool) -> u64 {
    panic!("Medición de CPU disponible en Windows y Linux de 64 bits")
}

#[derive(Clone, Copy)]
struct Marca {
    reloj: Instant,
    proceso: u64,
    observador: u64,
}
impl Marca {
    fn ahora() -> Self {
        Self { reloj: Instant::now(), proceso: cpu_ns(false), observador: cpu_ns(true) }
    }
    fn tramo(self, fin: Self) -> Value {
        let real = (fin.reloj - self.reloj).as_secs_f64() * 1000.;
        let consumo = fin.proceso.saturating_sub(self.proceso);
        let muestreo = fin.observador.saturating_sub(self.observador);
        let cpu = consumo.saturating_sub(muestreo) as f64 / 1e6;
        json!({"real_ms":real, "cpu_ms":cpu, "observador_ms":muestreo as f64/1e6, "nucleos_medios":cpu/real})
    }
}

#[derive(Default, Clone, Copy)]
struct Ronda {
    tandas: usize,
    hechas: usize,
    inicio: Option<Marca>,
    fin: Option<Marca>,
    muestras: usize,
    intervalo_max_ms: f64,
}

impl Ronda {
    fn json(&self, i: usize) -> Value {
        let tramo = self.inicio.zip(self.fin).map(|(a, b)| a.tramo(b));
        json!({"ronda":i+1, "tandas":self.tandas, "inicio_hechas":self.hechas, "muestras":self.muestras,
            "intervalo_max_ms":self.intervalo_max_ms, "final":tramo})
    }
}

/// El hilo principal solo observa. Los relojes arrancan antes de dar la señal
/// al trabajador. La recreación y la corrección se miden aparte.
fn medir(sc: &mut Escena, original: &[u8]) -> (precision::Registro, Value, Vec<Value>) {
    let ctl = Control::default();
    std::thread::scope(|scope| {
        let (listo, inicio) = mpsc::sync_channel(0);
        let (fin, espera) = mpsc::channel();
        let control = &ctl;
        let tarea = scope.spawn(move || {
            inicio.recv().unwrap();
            let r = precision::afinar_contornos(sc, original, 0., control);
            fin.send(()).unwrap();
            r
        });
        let mut rondas = [Ronda::default(); 12];
        let desde = Marca::ahora();
        listo.send(()).unwrap();
        let mut anterior = desde;
        let hasta = loop {
            let terminado =
                !matches!(espera.recv_timeout(Duration::from_millis(1)), Err(mpsc::RecvTimeoutError::Timeout));
            let p = ctl.progreso();
            let ahora = Marca::ahora();
            if p.ronda > 0 && p.tandas > 0 && p.hechas <= p.tandas {
                let r = &mut rondas[p.ronda - 1];
                r.tandas = p.tandas;
                // Primer instante observado con al menos 80 % hecho. No estimar
                // rondas en las que se saltó directamente al 100 %.
                if p.hechas >= p.tandas - p.tandas / 5 && r.fin.is_none() {
                    r.intervalo_max_ms = r.intervalo_max_ms.max((ahora.reloj - anterior.reloj).as_secs_f64() * 1000.);
                    r.muestras += 1;
                    if p.hechas == p.tandas {
                        r.fin = Some(ahora);
                    } else if r.inicio.is_none() {
                        r.inicio = Some(ahora);
                        r.hechas = p.hechas;
                    }
                }
            }
            if terminado {
                break ahora;
            }
            anterior = ahora;
        };
        let registro = tarea.join().unwrap();
        let datos = rondas[..registro.rondas].iter().enumerate().map(|(i, r)| r.json(i)).collect();
        (registro, desde.tramo(hasta), datos)
    })
}

fn distintos(a: &[u8], b: &[u8]) -> usize {
    assert_eq!(a.len(), b.len());
    a.chunks_exact(4).zip(b.chunks_exact(4)).filter(|(p, q)| p != q).count()
}

fn huella(datos: &[u8]) -> String {
    format!("{:x}", Sha256::digest(datos))
}

fn main() {
    let ruta = PathBuf::from(std::env::args_os().nth(1).expect("Uso: medir_afinando IMAGEN"));
    let im = entrada::abrir_archivo(&ruta).expect("abrir imagen");
    let nombre = ruta.file_name().unwrap().to_string_lossy();
    let hilos = rayon::current_num_threads();
    let t0 = Instant::now();
    let r = entrada::recrear(&nombre, &im, &nucleo::Opts { jpeg: im.jpeg, tol_poli: 0.02, nb: 8, planas: false })
        .expect("recrear");
    let mut sc = Escena::de(&r);
    let recrear = t0.elapsed().as_secs_f64() * 1000.;
    let antes = distintos(&precision::pintar(&sc, false), &im.rgba);
    let (reg, medida, rondas) = medir(&mut sc, &im.rgba);
    assert!(!reg.parado && sc.exacta.is_empty());
    let svg = huella(sc.svg().as_bytes());
    let px = precision::pintar(&sc, false);
    let despues = distintos(&px, &im.rgba);
    let t1 = Instant::now();
    let exacta = precision::solo_exacta(&mut sc, &im.rgba);
    let corregir = t1.elapsed().as_secs_f64() * 1000.;
    let resultado = json!({
        "imagen":nombre,"w":im.w,"h":im.h,"entrada_rgba_sha256":huella(&im.rgba),
        "avx2_fma":recrear_nucleo::cpu::avanzada(),"hilos":hilos,"recrear_ms":recrear,
        "afinar":medida,"rondas":rondas,"probados":reg.probados,"movidos":reg.movidos,"olas":reg.olas,
        "pixeles_antes":antes,"pixeles_afinados_distintos":despues,"formas_svg_sha256":svg,
        "formas_rgba_sha256":huella(&px),"corregir_ms":corregir,"corregidos":exacta.pixeles,
        "restan":exacta.quedan,"restan_svg":exacta.quedan_svg,
        "total_ms":recrear + medida["real_ms"].as_f64().unwrap() + corregir
    });
    println!("{resultado}");
}
