//! Consumo observado del proceso, con el reloj real del trabajo de afinado.
//! El tiempo incluye la interfaz. No son ciclos útiles ni carga global del sistema.
#[cfg(windows)]
fn cpu_ms() -> Option<f64> {
    use std::ffi::c_void;
    #[repr(C)]
    #[derive(Default)]
    struct Filetime {
        bajo: u32,
        alto: u32,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn GetProcessTimes(
            h: *mut c_void,
            a: *mut Filetime,
            b: *mut Filetime,
            k: *mut Filetime,
            u: *mut Filetime,
        ) -> i32;
    }
    let (mut a, mut b, mut k, mut u): (Filetime, Filetime, Filetime, Filetime) = Default::default();
    // SAFETY: las cuatro salidas de GetProcessTimes son independientes y válidas.
    if unsafe { GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u) } == 0 {
        return None;
    }
    let ticks = |t: Filetime| (u64::from(t.alto) << 32) | u64::from(t.bajo);
    Some((ticks(k) + ticks(u)) as f64 / 10_000.)
}

#[cfg(all(target_os = "linux", target_pointer_width = "64"))]
fn cpu_ms() -> Option<f64> {
    #[repr(C)]
    struct Ts {
        s: i64,
        ns: i64,
    }
    unsafe extern "C" {
        fn clock_gettime(id: i32, res: *mut Ts) -> i32;
    }
    let mut t = Ts { s: 0, ns: 0 };
    // SAFETY: almacenamiento para timespec de Linux de 64 bits, CLOCK_PROCESS_CPUTIME_ID.
    if unsafe { clock_gettime(2, &mut t) } != 0 {
        return None;
    }
    Some(t.s as f64 * 1_000. + t.ns as f64 / 1e6)
}
#[cfg(not(any(windows, all(target_os = "linux", target_pointer_width = "64"))))]
fn cpu_ms() -> Option<f64> {
    None
}

#[derive(Default)]
pub(super) struct Medidor {
    ultimo: Option<(u64, f64, usize, usize)>,
    carga: Option<(f64, Option<f64>)>,
    hilos: usize,
}

impl Medidor {
    pub(super) fn observar(&mut self, p: &recrear_nucleo::precision::Progreso) -> Option<String> {
        if self.hilos == 0 {
            self.hilos = recrear_nucleo::equipo::hilos();
        }
        if self
            .ultimo
            .is_none_or(|(t, _, _, _)| p.ms.saturating_sub(t) >= 500)
        {
            self.registrar(p.ms, cpu_ms()?, p.ronda, p.hechas);
        }
        let (uso, vel) = self.carga?;
        let ritmo = vel
            .map(|v| format!("  ·  {v:.1} tandas/s"))
            .unwrap_or_default();
        Some(
            format!(
                "CPU del proceso  {:.1} %  ·  {:.2} hilos equivalentes{ritmo}",
                100. * uso / self.hilos as f64,
                uso
            )
            .replace('.', ","),
        )
    }

    fn registrar(&mut self, ms: u64, cpu: f64, ronda: usize, hechas: usize) {
        if let Some((t, c, r, n)) = self.ultimo {
            let dt = ms.saturating_sub(t) as f64;
            self.carga = if dt == 0. || cpu < c {
                None
            } else {
                let ritmo =
                    (r == ronda && r != 0 && hechas >= n).then(|| (hechas - n) as f64 * 1000. / dt);
                Some(((cpu - c) / dt, ritmo))
            };
        }
        self.ultimo = Some((ms, cpu, ronda, hechas));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn diferencia_de_relojes_y_cambio_de_ronda() {
        let mut m = Medidor::default();
        m.registrar(100, 600., 1, 10);
        assert_eq!(m.carga, None);
        m.registrar(600, 1600., 1, 50);
        assert_eq!(m.carga, Some((2., Some(80.))));
        m.registrar(1600, 3100., 2, 5);
        assert_eq!(m.carga, Some((1.5, None)));
        m.registrar(1600, 3100., 2, 8);
        assert_eq!(m.carga, None);
    }
}
