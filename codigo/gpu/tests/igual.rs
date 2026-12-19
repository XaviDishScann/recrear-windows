//! GPU = CPU, bit a bit, en imágenes al azar de muchos tamaños, con trozos pequeños para cruzar los bordes de trozo.
//! Sin gráfica (ni emulada) la prueba se salta y lo dice.
use recrear_gpu::{cpu, Gpu};

fn azar(s: &mut u64) -> u64 { *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s }

#[test]
fn gpu_igual_que_cpu() {
    // trozos de 8 KiB: una imagen de 300 px de ancho cabe en 4 filas por trozo
    unsafe { std::env::set_var("RECREAR_GPU_TROZO_KB", "8"); }
    let Some(g) = Gpu::sin_comprobar() else { eprintln!("sin GPU: prueba saltada"); return };
    eprintln!("GPU: {}", g.describe());
    assert!(g.autoprueba());
    let mut s = 88172645463325252u64;
    for &(w, h) in &[(1usize, 1usize), (1, 50), (31, 31), (32, 9), (33, 17), (64, 64), (300, 41), (1000, 7), (257, 129)] {
        let n = w * h;
        let ori: Vec<u8> = (0..n * 4).map(|_| azar(&mut s) as u8).collect();
        for &frac in &[0u64, 3, 1000] {
            let mut px = ori.clone();
            for i in 0..n { let r = azar(&mut s); if frac > 0 && r % frac == 0 { let k = (r >> 9) as usize % 4; px[i * 4 + k] = (r >> 20) as u8; } }
            let mut sv = px.clone(); for i in 0..n { if azar(&mut s) % 4 == 0 { sv[i * 4 + 2] = sv[i * 4 + 2].wrapping_add(1); } }
            let o = g.subir(&ori, w, h);
            for thr in [0u32, 1, 2, 6, 128, 255] {
                let m = g.mapa(&o, &px, thr); let (mc, nc) = cpu::mapa(&px, &ori, thr);
                assert_eq!(m.bytes(), mc, "mapa {w}×{h} thr {thr}"); assert_eq!(m.cuenta, nc); assert_eq!(g.distintos(&o, &px, thr), nc);
            }
            let c = g.corregir(&o, &px, &sv); let (cc, ncc) = cpu::corregir(&ori, &px, &sv);
            assert_eq!(c.bytes(), cc, "corregir {w}×{h}"); assert_eq!(c.cuenta, ncc);
            assert_eq!(g.vecinos(&px, &ori, w, h).bytes(), cpu::vecinos(&px, &ori, w, h), "vecinos {w}×{h}");
            assert_eq!(g.diferencias(&ori, &px, w, h), cpu::diferencias(&ori, &px), "diferencias {w}×{h}");
        }
    }
}
