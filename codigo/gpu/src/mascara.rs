//! Desempaquetado de la respuesta de wgpu. Una palabra contiene 32 píxeles,
//! pero el núcleo espera un byte (0 o 1) por píxel, sin relleno al fin de fila.
const TABLA: [[u8; 8]; 256] = {
    let mut tabla = [[0; 8]; 256];
    let mut n = 0;
    while n < 256 {
        let mut b = 0;
        while b < 8 {
            tabla[n][b] = ((n >> b) & 1) as u8;
            b += 1;
        }
        n += 1;
    }
    tabla
};

pub(super) fn expandir(f: &mut [u8], fila: &[u32]) {
    let completas = f.len() / 32;
    let mut grupos = f.chunks_exact_mut(32);
    for (destino, &palabra) in grupos.by_ref().zip(fila) {
        for (octeto, b) in destino.chunks_exact_mut(8).zip(palabra.to_le_bytes()) {
            octeto.copy_from_slice(&TABLA[b as usize]);
        }
    }
    for (x, dst) in grupos.into_remainder().iter_mut().enumerate() {
        *dst = ((fila[completas] >> x) & 1) as u8;
    }
}
