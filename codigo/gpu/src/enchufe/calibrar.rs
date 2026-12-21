//! Coste de comparar una escena, desde la memoria de la CPU hasta el resultado
//! utilizable por el núcleo. Se ejecuta en el hilo de instalación, con datos
//! sintéticos y sin retener imágenes del usuario.
use super::S;
use crate::Gpu;
use recrear_nucleo::comparar::{Cpu, Sesion};
use std::time::{Duration, Instant};

// Anchos impares para verificar también el relleno de la última palabra.
const TALLAS: [(usize, usize); 2] = [(1023, 512), (2049, 1024)];
const PARES: usize = 3;

#[derive(Debug, Default, PartialEq)]
pub(super) struct Plan {
    pub sesion: Option<usize>,
    pub vecinos: Option<usize>,
    manual: bool,
}

impl Plan {
    fn de_medidas([pequena, grande]: [[bool; 2]; 2]) -> Self {
        // No extender una victoria aislada en la talla pequeña a imágenes grandes.
        let desde = |i: usize| {
            grande[i].then(|| {
                let (w, h) = TALLAS[usize::from(!pequena[i])];
                w * h
            })
        };
        Self {
            sesion: desde(0),
            vecinos: desde(1),
            manual: false,
        }
    }

    fn manual(min: usize) -> Self {
        Self {
            sesion: Some(min),
            vecinos: Some(min),
            manual: true,
        }
    }

    pub fn descripcion(&self) -> String {
        let ruta = |min| match min {
            Some(0) => "GPU".to_string(),
            Some(x) => format!("GPU desde {x} px"),
            None => "CPU".to_string(),
        };
        if self.manual {
            format!("manual · {}", ruta(self.sesion))
        } else {
            format!(
                "sesión {} · vecinos {}",
                ruta(self.sesion),
                ruta(self.vecinos)
            )
        }
    }
}

// Requiere ventaja de al menos 15 % en la mediana Y en dos de tres ensayos
// emparejados. Evita habilitar la GPU por una pausa aislada en la CPU.
#[derive(Default)]
struct Tiempos {
    cpu: [Duration; PARES],
    gpu: [Duration; PARES],
}

impl Tiempos {
    fn gana_gpu(&self) -> bool {
        let gana = |c: Duration, g: Duration| {
            !c.is_zero() && !g.is_zero() && 100 * g.as_nanos() <= 85 * c.as_nanos()
        };
        let mediana = |mut t: [Duration; PARES]| {
            t.sort_unstable();
            t[PARES / 2]
        };
        gana(mediana(self.cpu), mediana(self.gpu))
            && (0..PARES)
                .filter(|&i| gana(self.cpu[i], self.gpu[i]))
                .count()
                > PARES / 2
    }

    fn comparar<T: PartialEq>(
        &mut self,
        i: usize,
        cpu: impl FnOnce() -> T,
        gpu: impl FnOnce() -> T,
    ) -> bool {
        fn cronometrar<T>(f: impl FnOnce() -> T, tiempo: &mut Duration) -> T {
            let inicio = Instant::now();
            let v = f();
            *tiempo = inicio.elapsed();
            v
        }
        if i % 2 == 0 {
            cronometrar(cpu, &mut self.cpu[i]) == cronometrar(gpu, &mut self.gpu[i])
        } else {
            cronometrar(gpu, &mut self.gpu[i]) == cronometrar(cpu, &mut self.cpu[i])
        }
    }
}

fn muestra(w: usize, h: usize) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    // Fondos lisos, límites de piezas, texto fino y textura. Mezcla errores
    // de 1 y de varios niveles. Los cambios solo en alfa no deben contar.
    let mut original = vec![0u8; w * h * 4];
    for (i, p) in original.chunks_exact_mut(4).enumerate() {
        let (x, y) = (i % w, i / w);
        let tono = if y < h / 2 {
            if y % 31 == 0 || x % 73 == 0 { 22 } else { 240 }
        } else {
            ((x / 13) * 5 + y / 7) as u8
        };
        p.copy_from_slice(&[tono, tono.wrapping_mul(3), tono ^ 35, 255]);
    }
    let mut lienzo = original.clone();
    let mut svg = original.clone();
    for i in (0..w * h * 4).step_by(4 * 11) {
        lienzo[i] ^= 7;
    }
    for i in (1..w * h * 4).step_by(4 * 37) {
        lienzo[i] ^= 1;
    }
    for i in (2..w * h * 4).step_by(4 * 31) {
        svg[i] ^= 1;
    }
    for i in (3..w * h * 4).step_by(4 * 13) {
        svg[i] = 0;
    }
    (original, lienzo, svg)
}

fn medir(g: &Gpu, limite: Duration, informar: bool) -> Option<Plan> {
    let inicio = Instant::now();
    let mut victorias = [[false; 2]; 2];
    for (k, (w, h)) in TALLAS.into_iter().enumerate() {
        // Comprobar entre pares. No se interrumpe una transferencia en curso.
        if inicio.elapsed() >= limite || recrear_nucleo::equipo::memoria().1 < 384 << 20 {
            return Some(Plan::default());
        }
        let (ori, px, svg) = muestra(w, h);
        let mut sesion = Tiempos::default();
        let mut vecinos = Tiempos::default();
        let pasada = |s: &dyn Sesion| {
            (
                s.mapa(&px, 1),
                s.distintos(&px, 0),
                s.corregir(&px, &svg),
                s.distintos(&svg, 0),
            )
        };
        for i in 0..PARES {
            if inicio.elapsed() >= limite {
                return Some(Plan::default());
            }
            if !sesion.comparar(
                i,
                || pasada(&Cpu { original: &ori }),
                || {
                    pasada(&S {
                        g,
                        o: g.subir(&ori, w, h),
                    })
                },
            ) || !vecinos.comparar(
                i,
                || crate::cpu::vecinos(&px, &ori, w, h),
                || g.vecinos(&px, &ori, w, h).bytes(),
            ) {
                // Una discrepancia invalida el adaptador completo.
                return None;
            }
        }
        victorias[k] = [sesion.gana_gpu(), vecinos.gana_gpu()];
        if informar {
            for (nombre, t) in [("sesion", sesion), ("vecinos", vecinos)] {
                let us = |d: Duration| d.as_micros();
                eprintln!(
                    "GPU {w}x{h} {nombre} µs CPU {:?} GPU {:?} gana_gpu={}",
                    t.cpu.map(us),
                    t.gpu.map(us),
                    t.gana_gpu()
                );
            }
        }
    }
    Some(Plan::de_medidas(victorias))
}

pub(super) fn plan(g: &Gpu) -> Option<Plan> {
    if let Some(min) = std::env::var("RECREAR_GPU_MIN_PX")
        .ok()
        .and_then(|v| v.parse().ok())
    {
        return Some(Plan::manual(min));
    }
    medir(
        g,
        Duration::from_secs(1),
        std::env::var_os("RECREAR_TIEMPOS").is_some(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seleccion_independiente_y_minimo_manual() {
        let p = Plan::de_medidas([[true, false], [true, true]]);
        assert_eq!(p.sesion, Some(1023 * 512));
        assert_eq!(p.vecinos, Some(2049 * 1024));
        assert_eq!(
            Plan::de_medidas([[true, true], [false, false]]),
            Plan::default()
        );
        assert_eq!(Plan::manual(0).sesion, Some(0));
        assert_eq!(Plan::manual(1234).vecinos, Some(1234));
    }

    #[test]
    fn exige_igualdad_y_ventaja_repetida() {
        let ms = Duration::from_millis;
        let mut t = Tiempos {
            cpu: [ms(100); 3],
            gpu: [ms(85), ms(75), ms(200)],
        };
        assert!(t.gana_gpu());
        t.gpu[0] = ms(86);
        assert!(!t.gana_gpu());
        t.cpu = [ms(1), ms(100), ms(1000)];
        t.gpu = [ms(5), ms(90), ms(8)];
        assert!(!t.gana_gpu());
        assert!(!t.comparar(0, || (vec![0, 1], 1), || (vec![1, 0], 1)));
        assert!(!t.comparar(1, || (vec![1, 0], 1), || (vec![1, 0], 0)));
        assert!(!Tiempos::default().gana_gpu());
    }

    #[test]
    #[ignore = "Medición de la gráfica del equipo, también admite software de prueba"]
    fn medir_adaptador() {
        let g = Gpu::nueva().expect("Sin adaptador validado");
        eprintln!("{} · {} hilos", g.describe(), rayon::current_num_threads());
        assert_eq!(medir(&g, Duration::ZERO, false), Some(Plan::default()));
        let p = medir(&g, Duration::MAX, true).expect("La CPU y la GPU no coinciden");
        eprintln!("{}", p.descripcion());
    }
}
