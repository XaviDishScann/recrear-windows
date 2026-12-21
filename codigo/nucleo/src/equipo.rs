//! Lo que el programa sabe del equipo en el que corre: hilos y memoria. Con eso reparte el trabajo y decide cuánta
//! memoria puede pedir de una vez. Nada de esto cambia el resultado: solo el tamaño de las tandas y los hilos.

/// Memoria física total y disponible ahora, en bytes.
pub fn memoria() -> (u64, u64) {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct MemStatusEx { len: u32, load: u32, total: u64, avail: u64, tot_pf: u64, av_pf: u64, tot_v: u64, av_v: u64, av_ext: u64 }
        #[link(name = "kernel32")]
        unsafe extern "system" { fn GlobalMemoryStatusEx(b: *mut MemStatusEx) -> i32; }
        let mut m = MemStatusEx { len: std::mem::size_of::<MemStatusEx>() as u32, load: 0, total: 0, avail: 0, tot_pf: 0, av_pf: 0, tot_v: 0, av_v: 0, av_ext: 0 };
        if unsafe { GlobalMemoryStatusEx(&mut m) } != 0 { return (m.total, m.avail); }
        (8 << 30, 4 << 30)
    }
    #[cfg(not(windows))]
    {
        let t = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
        let campo = |k: &str| t.lines().find(|l| l.starts_with(k)).and_then(|l| l.split_whitespace().nth(1)).and_then(|v| v.parse::<u64>().ok()).map(|v| v * 1024);
        let mut total = campo("MemTotal:").unwrap_or(8 << 30); let mut libre = campo("MemAvailable:").unwrap_or(total / 2);
        // en un contenedor manda el límite del cgroup
        if let Some(lim) = std::fs::read_to_string("/sys/fs/cgroup/memory.max").ok().and_then(|v| v.trim().parse::<u64>().ok()) {
            let usado = std::fs::read_to_string("/sys/fs/cgroup/memory.current").ok().and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(0);
            total = total.min(lim); libre = libre.min(lim.saturating_sub(usado));
        }
        (total, libre)
    }
}

/// Cuánta memoria puede pedir de una vez un paso que se reparte en tandas: la cuarta parte de la disponible,
/// como máximo 16 GB. Se puede fijar con RECREAR_MEMORIA_MB (para las pruebas).
/// Si hay varias teselas trabajando a la vez, el tope se reparte entre ellas.
pub fn presupuesto_bytes() -> usize {
    let n = CONCURRENTES.load(std::sync::atomic::Ordering::Relaxed).max(1);
    if let Some(mb) = std::env::var("RECREAR_MEMORIA_MB").ok().and_then(|v| v.parse::<usize>().ok()) { return mb.saturating_mul(1 << 20).max(1) / n; }
    let (_, libre) = memoria();
    ((libre / 4).min(16 << 30) as usize / n).max(1 << 20)
}

static CONCURRENTES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);
/// Cuántas teselas comparten ahora la memoria (lo fija analyze_tiled).
pub fn fijar_concurrentes(n: usize) { CONCURRENTES.store(n.max(1), std::sync::atomic::Ordering::Relaxed); }

/// Hilos de cálculo disponibles.
pub fn hilos() -> usize { std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) }

/// Cuántas teselas se reconstruyen a la vez: tantas como hilos, salvo que la memoria disponible no alcance.
/// bytes_px es lo que ocupa una tesela por píxel en su peor momento: en una foto o un escaneo (con validación de piezas
/// pequeñas) se midieron ~1.320 B/px (pico de 5,7 GB por tesela) con una foto de 10 MP de 2 millones de piezas pequeñas; se usa 1.600; sin validación, bastante menos.
/// Con 6/10 de la memoria libre como tope. Se vuelve a calcular antes de cada grupo, con la memoria libre de ese momento.
/// El número de teselas a la vez no cambia el resultado. Se puede fijar con RECREAR_TESELAS (para las pruebas).
pub fn teselas_a_la_vez(px_tesela: usize, bytes_px: u64) -> usize {
    if let Some(n) = std::env::var("RECREAR_TESELAS").ok().and_then(|v| v.parse::<usize>().ok()) { return n.max(1); }
    cupo(memoria().1,px_tesela,bytes_px,rayon::current_num_threads())
}

mod topologia;
pub use topologia::{detectar,Topologia};

/// La variante compatible y la AVX2 usan la misma política. Un ajuste explícito
/// de Rayon prevalece sobre el tamaño automático.
pub fn iniciar() {
    if std::env::var_os("RAYON_NUM_THREADS").is_some() {return}
    let h=topologia::limite(hilos(),detectar());
    let _ = rayon::ThreadPoolBuilder::new().num_threads(h).build_global();
}

/// Número de tareas que caben simultáneamente, aun si se agotó la memoria
/// estimada. La aplicación debe poder terminar al menos una de ellas.
fn cupo(libre:u64,px:usize,bytes_px:u64,hilos:usize)->usize{
    let por=(px.max(1) as u64).saturating_mul(bytes_px.max(1));
    let tope=(libre/10).saturating_mul(6);
    ((tope/por) as usize).clamp(1,hilos.max(1))
}

/// Límite para la estimación de ruido y la preparación de color, antes
/// de reservar las teselas de la reconstrucción propiamente dicha.
pub fn preprocesar(px:usize,bytes_px:u64)->usize{
    cupo(memoria().1,px,bytes_px,rayon::current_num_threads())
}

#[cfg(test)]
mod pruebas{
    use super::*;
    #[test] fn respeta_memoria_y_paralelismo(){
        assert_eq!(cupo(0,0,0,0),1);
        assert_eq!(cupo(2<<30,2048*2048,1600,16),1);
        assert_eq!(cupo(32<<30,2048*2048,1600,16),3);
        assert_eq!(cupo(32<<30,2048*2048,28,12),12);
        assert_eq!(cupo(u64::MAX,usize::MAX,1600,16),1);
    }
}
