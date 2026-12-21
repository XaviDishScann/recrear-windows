//! Copiar junto a base.rs y candidata.rs en una carpeta temporal. Ver README.
mod base;
mod candidata;
use std::{hint::black_box, time::Instant};

fn cronometrar<T: Eq>(a: impl Fn() -> T, b: impl Fn() -> T) -> Vec<[u128; 2]> {
    let una = |f: &dyn Fn() -> T| {
        let t = Instant::now();
        let v = black_box(f());
        (t.elapsed().as_micros(), v)
    };
    assert!(a() == b());
    (0..10)
        .map(|n| {
            let (x, y) = if n % 2 == 0 {
                (una(&a), una(&b))
            } else {
                let y = una(&b);
                (una(&a), y)
            };
            assert!(x.1 == y.1);
            [x.0, y.0]
        })
        .collect()
}

fn main() {
    let (w, h) = (3841usize, 2161usize);
    let mut seed = 137u32;
    let mut entero = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 24) as u8
    };
    let src: Vec<u8> = (0..4 * w * h).map(|_| entero()).collect();
    let mut lienzo = src.clone();
    let mut svg = src.clone();
    for i in (0..lienzo.len()).step_by(17) {
        lienzo[i] ^= entero();
    }
    for i in (1..svg.len()).step_by(19) {
        svg[i] ^= entero();
    }
    let a = base::sesion(&src, w, h);
    let b = candidata::sesion(&src, w, h);
    println!(
        "{{\"ancho\":{w},\"alto\":{h},\"hilos\":{},",
        rayon::current_num_threads()
    );
    println!(
        "\"mapa_us\":{:?},",
        cronometrar(|| a.mapa(&lienzo, 8), || b.mapa(&lienzo, 8))
    );
    println!(
        "\"distintos_us\":{:?},",
        cronometrar(|| a.distintos(&lienzo, 8), || b.distintos(&lienzo, 8))
    );
    println!(
        "\"corregir_us\":{:?}}}",
        cronometrar(|| a.corregir(&lienzo, &svg), || b.corregir(&lienzo, &svg))
    );
}
