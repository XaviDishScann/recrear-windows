//! Topología para diagnóstico y tamaño del grupo de trabajo. El sistema operativo
//! decide dónde se ejecuta cada hilo, también en procesadores heterogéneos.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Topologia {
    pub logicos: usize,
    pub fisicos: usize,
    pub clases: usize,
    pub grupos: usize,
}

#[cfg(any(windows, test))]
fn conjuntos(bytes: &[u8], afinidad: Option<usize>) -> Option<Topologia> {
    use std::collections::BTreeSet;
    let (mut logicos, mut fisicos, mut clases, mut grupos) = (
        BTreeSet::new(),
        BTreeSet::new(),
        BTreeSet::new(),
        BTreeSet::new(),
    );
    let mut v = bytes;
    while !v.is_empty() {
        let tam = u32::from_le_bytes(v.get(..4)?.try_into().ok()?) as usize;
        if tam < 8 || tam > v.len() {
            return None;
        }
        let (registro, resto) = v.split_at(tam);
        v = resto;
        // SYSTEM_CPU_SET_INFORMATION. Saltar tipos futuros usando Size.
        if registro[4..8] != [0; 4] {
            continue;
        }
        let r = registro.get(12..20)?;
        let grupo = u16::from_le_bytes([r[0], r[1]]);
        let (indice, nucleo, clase, estado) = (r[2], r[3], r[6], r[7]);
        // Allocated sin AllocatedToTargetProcess indica un procesador reservado.
        // Parked es temporal, el planificador lo puede reactivar según la demanda.
        if estado & 6 == 2 {
            continue;
        }
        if let Some(mask) = afinidad {
            if indice as u32 >= usize::BITS || mask & (1usize << indice) == 0 {
                continue;
            }
        }
        logicos.insert((grupo, indice));
        fisicos.insert((grupo, nucleo));
        grupos.insert(grupo);
        clases.insert(clase);
    }
    (!logicos.is_empty()).then_some(Topologia {
        logicos: logicos.len(),
        fisicos: fisicos.len(),
        clases: clases.len(),
        grupos: grupos.len(),
    })
}

#[cfg(windows)]
fn consultar() -> Option<Topologia> {
    use std::ffi::c_void;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn GetSystemCpuSetInformation(
            buf: *mut c_void,
            tam: u32,
            escritos: *mut u32,
            proceso: *mut c_void,
            flags: u32,
        ) -> i32;
        fn GetProcessAffinityMask(
            proceso: *mut c_void,
            proceso_mask: *mut usize,
            sistema_mask: *mut usize,
        ) -> i32;
        fn GetActiveProcessorGroupCount() -> u16;
    }
    // SAFETY: el pseudoidentificador corresponde al proceso actual. La consulta inicial
    // solo solicita la longitud. El búfer de u64 respeta la alineación en Windows x64.
    let proceso = unsafe { GetCurrentProcess() };
    let mut necesarios = 0;
    unsafe {
        GetSystemCpuSetInformation(std::ptr::null_mut(), 0, &mut necesarios, proceso, 0);
    }
    if necesarios == 0 || necesarios > 16 * 1024 * 1024 {
        return None;
    }
    let mut memoria = vec![0u64; (necesarios as usize).div_ceil(8)];
    let mut usados = 0;
    // SAFETY: el búfer es escribible y su tamaño en bytes es al menos necesarios.
    if unsafe {
        GetSystemCpuSetInformation(
            memoria.as_mut_ptr().cast(),
            necesarios,
            &mut usados,
            proceso,
            0,
        )
    } == 0
        || usados > necesarios
    {
        return None;
    }
    let (mut mask, mut sistema) = (0usize, 0usize);
    // SAFETY: ambas máscaras se escriben en almacenamiento local válido. La máscara de
    // un grupo no identifica a los procesadores de otros grupos.
    let afinidad = unsafe {
        (GetActiveProcessorGroupCount() == 1
            && GetProcessAffinityMask(proceso, &mut mask, &mut sistema) != 0)
            .then_some(mask)
    };
    // SAFETY: solo se leen los bytes inicializados dentro de la reserva vigente.
    conjuntos(
        unsafe { std::slice::from_raw_parts(memoria.as_ptr().cast(), usados as usize) },
        afinidad,
    )
}

pub fn detectar() -> Topologia {
    #[cfg(windows)]
    if let Some(t) = consultar() {
        return t;
    }
    Topologia {
        logicos: super::hilos(),
        ..Topologia::default()
    }
}

pub(super) fn limite(disponibles: usize, t: Topologia) -> usize {
    // No superar las restricciones de paralelismo de la cuenta, proceso o contenedor.
    disponibles.min(t.logicos).max(1)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn registro(g: u16, i: u8, c: u8, k: u8, f: u8) -> Vec<u8> {
        let mut r = vec![0; 32];
        r[0] = 32;
        r[12..14].copy_from_slice(&g.to_le_bytes());
        r[14] = i;
        r[15] = c;
        r[18] = k;
        r[19] = f;
        r
    }
    #[test]
    fn distingue_grupos_afinidad_y_reservas() {
        let v = [
            registro(0, 0, 0, 0, 1),
            registro(0, 1, 0, 0, 0),
            registro(0, 2, 1, 2, 6),
            registro(0, 3, 2, 2, 2),
            registro(1, 0, 0, 2, 0),
        ]
        .concat();
        let t = conjuntos(&v, None).unwrap();
        assert_eq!(
            t,
            Topologia {
                logicos: 4,
                fisicos: 3,
                clases: 2,
                grupos: 2
            }
        );
        assert_eq!(limite(2, t), 2);
        assert_eq!(limite(12, t), 4);
        assert_eq!(conjuntos(&v[..128], Some(5)).unwrap().logicos, 2);
        assert_eq!(conjuntos(&v[..127], None), None);
        assert_eq!(conjuntos(&[0; 32], None), None);
    }
}
