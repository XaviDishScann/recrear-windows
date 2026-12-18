// Compila el lector JPEG de Chrome 153 (c/blink_jpeg.c) contra el libjpeg-turbo que trae turbojpeg-sys.
fn main() {
    println!("cargo:rerun-if-changed=c/blink_jpeg.c");
    let inc = std::env::var("DEP_TURBOJPEG_INCLUDE").expect("turbojpeg-sys no dio su carpeta include");
    let mut b = cc::Build::new();
    b.file("c/blink_jpeg.c").opt_level(2).warnings(false);
    for p in inc.split(',') { if !p.is_empty() { b.include(p); } }
    b.compile("blink_jpeg");
}
