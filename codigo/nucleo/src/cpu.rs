//! El programa se compila dos veces: para cualquier PC x86-64 y para las CPU con AVX2 y FMA (x86-64-v3,
//! Intel desde 2013 y AMD desde 2015). Al arrancar, la versión para cualquier PC mira la CPU y, si tiene
//! esas instrucciones y está la otra versión al lado (nombre-avx2.exe), le pasa el trabajo.
//! Las dos dan los mismos bits (todas las cuentas son exactas o con redondeo correcto); solo cambia la velocidad.

/// true si este programa es la versión con AVX2 y FMA.
pub fn avanzada() -> bool { cfg!(all(target_feature = "avx2", target_feature = "fma")) }

/// Si la CPU admite la versión AVX2 y está instalada, la ejecuta con los mismos argumentos y sale con su código.
/// RECREAR_CPU_BASICA=1 obliga a quedarse en la versión para cualquier PC.
pub fn relanzar_si_conviene() {
    #[cfg(all(target_arch = "x86_64", not(all(target_feature = "avx2", target_feature = "fma"))))]
    {
        use std::is_x86_feature_detected as f;
        if std::env::var_os("RECREAR_CPU_BASICA").is_some() { return; }
        if !(f!("avx") && f!("avx2") && f!("fma") && f!("bmi1") && f!("bmi2") && f!("f16c") && f!("lzcnt") && f!("movbe") && f!("xsave")) { return; }
        let Ok(yo) = std::env::current_exe() else { return };
        let Some(nombre) = yo.file_stem().and_then(|s| s.to_str()) else { return };
        let ext = yo.extension().and_then(|s| s.to_str()).map(|e| format!(".{e}")).unwrap_or_default();
        let otro = yo.with_file_name(format!("{nombre}-avx2{ext}"));
        if !otro.is_file() { return; }
        if let Ok(s) = std::process::Command::new(&otro).args(std::env::args_os().skip(1)).status() {
            std::process::exit(s.code().unwrap_or(1));
        }
    }
}
