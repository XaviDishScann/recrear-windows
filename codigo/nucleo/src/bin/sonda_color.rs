fn main() {
    let a: Vec<String> = std::env::args().collect();
    let icc = std::fs::read(&a[1]).unwrap();
    let b = std::fs::read(&a[2]).unwrap();
    let (w, h) = (u32::from_le_bytes(b[0..4].try_into().unwrap()) as usize, u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize);
    let modo: u8 = a[4].parse().unwrap();
    let mut px = b[8..].to_vec();
    recrear_nucleo::chrome_dec::sonda_xform(&icc, w, h, &mut px, modo);
    let mut o = b[0..8].to_vec(); o.extend_from_slice(&px);
    std::fs::write(&a[3], o).unwrap();
}
