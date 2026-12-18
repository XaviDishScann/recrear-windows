use skia_safe::ColorSpace;
fn p(cs: &ColorSpace) -> *const skia_bindings::SkColorSpace { unsafe { *(cs as *const ColorSpace as *const *const skia_bindings::SkColorSpace) } }
fn main() {
    let icc = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let src = ColorSpace::new_icc(&icc).unwrap(); let dst = ColorSpace::new_srgb();
    unsafe {
        let mut tf = [0f32; 7]; skia_bindings::SkColorSpace_transferFn(p(&src), tf.as_mut_ptr());
        let mut inv: skia_bindings::skcms_TransferFunction = std::mem::zeroed(); skia_bindings::SkColorSpace_invTransferFn(p(&dst), &mut inv);
        let mut m: skia_bindings::skcms_Matrix3x3 = std::mem::zeroed(); skia_bindings::SkColorSpace_gamutTransformTo(p(&src), p(&dst), &mut m);
        let b = |x: f32| format!("{:08x}", x.to_bits());
        println!("srctf {}", tf.iter().map(|&x| b(x)).collect::<Vec<_>>().join(" "));
        println!("dstinv {}", [inv.g, inv.a, inv.b, inv.c, inv.d, inv.e, inv.f].iter().map(|&x| b(x)).collect::<Vec<_>>().join(" "));
        println!("m {}", m.vals.iter().flatten().map(|&x| b(x)).collect::<Vec<_>>().join(" "));
    }
}
