//! Prueba: decodifica con los códecs de Skia (gestión de color skcms a sRGB) y compone sobre blanco como el lienzo de Chrome.
//! skdec entrada salida.raw [rust|lib]
use skia_safe::{codec, Codec, ColorSpace, ColorType, AlphaType, ImageInfo, Data};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let bytes = std::fs::read(&a[1]).unwrap();
    
    let decs = vec![codec::jpeg_decoder::decoder(), codec::png_decoder::decoder()];
    let Some(mut c) = Codec::from_data_with_decoders(Data::new_copy(&bytes), &decs) else { eprintln!("no reconocido"); std::process::exit(2) };
    let d = c.dimensions();
    let info = ImageInfo::new(d, ColorType::RGBA8888, AlphaType::Premul, ColorSpace::new_srgb());
    let rb = info.min_row_bytes(); let mut px = vec![0u8; info.compute_byte_size(rb)];
    let r = c.get_pixels_with_options(&info, &mut px, rb, None);
    eprintln!("resultado {:?} {}x{} origen {:?} formato {:?}", r, d.width, d.height, c.origin(), c.encoded_format());
    if !matches!(r, codec::Result::Success | codec::Result::IncompleteInput | codec::Result::ErrorInInput) { std::process::exit(3) }
    for p in px.chunks_exact_mut(4) { let al = p[3] as u32; for k in 0..3 { p[k] = (p[k] as u32 + 255 - al) as u8; } p[3] = 255; }
    let mut o = (d.width as u32).to_le_bytes().to_vec(); o.extend((d.height as u32).to_le_bytes()); o.extend(&px);
    std::fs::write(&a[2], o).unwrap();
}
