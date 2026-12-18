// Compila el lector JPEG de Chrome 153 (c/blink_jpeg.c) contra el libjpeg-turbo que trae turbojpeg-sys,
// y las seis funciones de CORE-MATH (redondeo correcto) que usa el núcleo, dos veces:
// una para cualquier CPU x86-64 y otra con AVX2+FMA. El núcleo elige al arrancar según la CPU.
// Como las funciones están correctamente redondeadas, las dos dan los mismos bits; solo cambia la velocidad.
const CM: [&str; 6] = ["cbrt", "exp", "sin", "cos", "acos", "atan2"];

fn coremath(sufijo: &str, avanzada: bool) {
    let mut b = cc::Build::new();
    b.opt_level(2).warnings(false).cargo_warnings(false).include("c/coremath");
    for f in CM {
        b.file(format!("c/coremath/{f}.c"));
        b.define(&format!("cr_{f}"), Some(format!("cr_{f}_{sufijo}").as_str()));
    }
    if avanzada {
        let msvc = b.get_compiler().is_like_msvc() && !b.get_compiler().is_like_clang();
        if msvc { b.flag("/arch:AVX2"); } else { b.flag("-mavx2").flag("-mfma"); }
    }
    // Sin -ffast-math ni contracciones: el resultado no depende del compilador.
    if !b.get_compiler().is_like_msvc() || b.get_compiler().is_like_clang() { b.flag_if_supported("-ffp-contract=off"); }
    b.compile(&format!("coremath_{sufijo}"));
}

fn main() {
    println!("cargo:rerun-if-changed=c/blink_jpeg.c");
    println!("cargo:rerun-if-changed=c/coremath");
    let inc = std::env::var("DEP_TURBOJPEG_INCLUDE").expect("turbojpeg-sys no dio su carpeta include");
    let mut b = cc::Build::new();
    b.file("c/blink_jpeg.c").opt_level(2).warnings(false);
    for p in inc.split(',') { if !p.is_empty() { b.include(p); } }
    b.compile("blink_jpeg");

    coremath("base", false);
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("x86_64") { coremath("v3", true); }
}
