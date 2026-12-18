//! prueba_lineas FUENTES PLANTILLAS SALIDA [PLANTILLAS...] : la prueba de tests/lineas.js, nativa. Por cada línea de las plantillas
//! complejas: una caja en su sitio exacto (como si el lector acertara) con una fuente cualquiera (Montserrat 400, su tamaño); el
//! techo (la fuente, el tamaño y el sitio verdaderos, medidos igual, letra a letra o como tira) frente a lo que encuentra la
//! «Tipografía a medida» (con el motor), medido en el recorte de la verdad; la fuente y el estilo de cada letra y el tiempo.
use recrear_texto::editable::{maquetar, Caja, Giro};
use recrear_texto::fuentes::Catalogo;
use recrear_texto::lienzo::Img;
use recrear_texto::medida::{self as tm, Estilo};
use serde_json::{json, Value};
use std::path::Path;

fn caja(cat: &Catalogo, v: &Value, fam: &str, wt: u16, it: bool, size: f64, tr: f64) -> Caja {
    let mut e = Caja::nueva(v["x"].as_f64().unwrap(), v["y"].as_f64().unwrap(), fam, wt, size, v["color"].as_str().unwrap_or("#000000"), tr, v["texto"].as_str().unwrap()); e.it = it;
    e.bb = maquetar(&e, cat).caja; let giro = v["giro"].as_f64().unwrap_or(0.0);
    if giro.abs() > 0.05 { let a = giro.to_radians(); let bb = e.bb; let (u, w) = (bb[0] + bb[2] / 2.0 - e.x, bb[1] + bb[3] / 2.0 - e.y); let (c, s) = (a.cos(), a.sin()); e.t = Some(Giro { dx: (c * u - s * w) - u, dy: (s * u + c * w) - w, rot: giro }); }
    e
}
/// edAff de la caja y su inversa
fn aff(e: &Caja) -> impl Fn(f64, f64) -> [f64; 2] + '_ { move |x, y| match &e.t { None => [x, y], Some(t) => { let (px, py) = (e.bb[0] + e.bb[2] / 2.0, e.bb[1] + e.bb[3] / 2.0); let a = t.rot.to_radians(); let (u, v) = (x - px, y - py); [px + t.dx + u * a.cos() - v * a.sin(), py + t.dy + u * a.sin() + v * a.cos()] } } }
fn inv(e: &Caja) -> impl Fn(f64, f64) -> [f64; 2] + '_ { let a = aff(e); let o = a(0.0, 0.0); let ex = a(1.0, 0.0); let ey = a(0.0, 1.0); let (aa, b, c, d) = (ex[0] - o[0], ey[0] - o[0], ex[1] - o[1], ey[1] - o[1]); let det = aa * d - b * c;
    move |xx, yy| { let (u, w) = (xx - o[0], yy - o[1]); [(d * u - b * w) / det, (-c * u + aa * w) / det] } }

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (fdir, cdir, out) = (Path::new(&a[1]), Path::new(&a[2]), Path::new(&a[3]));
    let cat = Catalogo::cargar(fdir);
    let mut ps: Vec<String> = a[4..].to_vec();
    if ps.is_empty() { ps = std::fs::read_dir(cdir).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".png")).map(|n| n.trim_end_matches(".png").to_string()).collect(); ps.sort(); }
    let mut todo = vec![];
    for n in ps {
        let truth: Value = serde_json::from_str(&std::fs::read_to_string(cdir.join(format!("{n}.json"))).unwrap()).unwrap();
        let im = recrear_nucleo::entrada::abrir_archivo(&cdir.join(format!("{n}.png"))).unwrap(); let src = Img { w: im.w, h: im.h, rgba: im.rgba.clone() };
        let mut filas = vec![];
        for (k, v) in truth["lineas"].as_array().unwrap().iter().enumerate() {
            let (fv, wv, iv, tv, ev) = (v["fuente"].as_str().unwrap(), v["peso"].as_u64().unwrap() as u16, v["cursiva"].as_bool().unwrap_or(false), v["tam"].as_f64().unwrap(), v["espaciado"].as_f64().unwrap_or(0.0));
            let verdad = format!("{fv} {wv}{}{}{}", if iv { " cursiva" } else { "" }, if v["giro"].as_f64().unwrap_or(0.0) != 0.0 { format!(" giro {}°", v["giro"]) } else { String::new() }, if ev != 0.0 { format!(" espaciado {ev}") } else { String::new() });
            let e_t = caja(&cat, v, fv, wv, iv, tv, ev);
            let (mut st, sl) = match tm::setup(&src, &e_t, &cat) { Ok(x) => x, Err(er) => { eprintln!("   [{k}] {er}"); filas.push(json!({"k": k, "err": er})); continue; } };
            let l0: Vec<tm::Letra> = st.l0.iter().zip(&sl).map(|(l, q)| tm::Letra { tb: q.tb, ..l.clone() }).collect(); tm::sigma(&mut st, &l0); let techo_l = tm::score(&st, &l0);
            let sg_l = st.sg; let fam = cat.familia(fv).cloned().unwrap();
            let mut strt = tm::letra(&st.text.clone(), 0, Estilo { fam, wt: wv, it: iv }, l0[0].size, l0[0].x, l0[0].y, None); strt.ls = ev / 1000.0 * l0[0].size; strt.w = 1e5;
            tm::sigma(&mut st, std::slice::from_ref(&strt)); let techo_s = tm::score(&st, std::slice::from_ref(&strt)); if techo_l > techo_s { st.sg = sg_l; } let techo = techo_l.max(techo_s);
            let e_g = caja(&cat, v, "Montserrat", 400, false, tv, 0.0);
            let t0 = std::time::Instant::now();
            let r = match recrear_texto::motor::run(&src, &e_g, &cat, 0.002) { Ok(r) => r, Err(er) => { eprintln!("   [{k}] {er}"); filas.push(json!({"k": k, "err": er})); continue; } };
            let ms = t0.elapsed().as_millis();
            let (ag, it_) = (aff(&e_g), inv(&e_t)); let s = &r.s; let bg = |x: f64, y: f64| [(x - s.w as f64 / 2.0) / s.k + s.cxl, (y - s.h as f64 / 2.0) / s.k + s.cyl];
            let fw = |x: f64, y: f64| [st.w as f64 / 2.0 + st.k * (x - st.cxl), st.h as f64 / 2.0 + st.k * (y - st.cyl)]; let kk = st.k / s.k;
            let src_l: Vec<tm::Letra> = match &r.uni { Some(u) => u.lr.clone(), None => r.ls.clone() };
            let en_t: Vec<tm::Letra> = src_l.iter().map(|l| { let b = bg(l.x, l.y); let p = ag(b[0], b[1]); let q = it_(p[0], p[1]); let [x, y] = fw(q[0], q[1]); tm::Letra { x, y, size: l.size * kk, ls: l.ls * kk, w: l.w * kk, ..l.clone() } }).collect();
            st.f = s.f; tm::sigma(&mut st, &en_t); let en_techo = tm::score(&st, &en_t);
            let fam_v = r.ls.iter().filter(|l| l.st.fam.nombre == fv).count(); let wt_v = r.ls.iter().filter(|l| l.st.fam.nombre == fv && l.st.wt == wv && l.st.it == iv).count();
            let mut fams: Vec<String> = vec![]; for l in &r.ls { let f = format!("{} {}{}", l.st.fam.nombre, l.st.wt, if l.st.it { "i" } else { "" }); if !fams.contains(&f) { fams.push(f); } }
            eprintln!("   [{k}] «{}» ({verdad}) → techo {:.2} % (letras {:.1}, tira {:.1}) · encaje {:.2} %{} (en el recorte de la verdad {:.2} %) · fuente {fam_v}/{}, estilo {wt_v}/{} · {} s · K {:.2} F {} σ {:.2}/{:.2}",
                v["texto"].as_str().unwrap(), techo * 100.0, techo_l * 100.0, techo_s * 100.0, r.sc * 100.0, if r.uni.is_some() { " [tira]" } else { "" }, en_techo * 100.0, r.ls.len(), r.ls.len(), ms / 1000, s.k, s.f, s.sg, st.sg);
            eprintln!("       {}", fams.join(", "));
            filas.push(json!({"k": k, "texto": v["texto"], "verdad": verdad, "techo": techo, "techoL": techo_l, "techoS": techo_s, "sc": r.sc, "enTecho": en_techo, "uni": r.uni.is_some(), "famV": fam_v, "wtV": wt_v, "n": r.ls.len(), "ms": ms, "fams": fams}));
        }
        let d = out.join(&n); std::fs::create_dir_all(&d).unwrap(); std::fs::write(d.join("lineas.json"), serde_json::to_string_pretty(&json!({"plantilla": n, "filas": filas})).unwrap()).unwrap();
        eprintln!("{n}: hecha"); todo.push(json!({"plantilla": n, "filas": filas}));
    }
    std::fs::write(out.join("resumen.json"), serde_json::to_string_pretty(&todo).unwrap()).unwrap();
}
