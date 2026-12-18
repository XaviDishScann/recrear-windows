//! prueba_medida FUENTES CORPUS SALIDA [CASOS...] : la prueba de tests/medida.js («Tipografía a medida»), nativa.
//! Por caso: la caja que daría el lector (el texto bien leído, Montserrat 400, el tamaño medio y la línea base de la primera
//! letra), la tipografía a medida y la comparación letra a letra con la verdad (familia, grosor, cursiva, tamaño y sitio),
//! con el techo (la configuración verdadera medida igual). Escribe SALIDA/CASO/resultado.json y resumen.json.
use recrear_texto::editable::Caja;
use recrear_texto::fuentes::Catalogo;
use recrear_texto::lienzo::Img;
use recrear_texto::medida::{self as tm, Estilo, Letra};
use serde_json::{json, Value};
use std::path::Path;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (fdir, cdir, out) = (Path::new(&a[1]), Path::new(&a[2]), Path::new(&a[3]));
    let cat = Catalogo::cargar(fdir);
    let sin_motor = a.iter().any(|x| x == "--sin-motor"); let mut casos: Vec<String> = a[4..].iter().filter(|x| !x.starts_with("--")).cloned().collect();
    if casos.is_empty() { casos = ["hola", "recrear", "hola_limpio", "recrear_limpio", "una_fuente", "variable", "qr2026", "giradas", "arco", "estirada"].iter().map(|s| s.to_string()).collect(); }
    let mut res = vec![];
    for n in casos {
        let dir = out.join(&n); std::fs::create_dir_all(&dir).unwrap();
        let truth: Value = serde_json::from_str(&std::fs::read_to_string(cdir.join(format!("{n}.json"))).unwrap()).unwrap();
        let im = recrear_nucleo::entrada::abrir_archivo(&cdir.join(format!("{n}.png"))).unwrap();
        let src = Img { w: im.w, h: im.h, rgba: im.rgba.clone() };
        let ls = truth["letras"].as_array().unwrap(); let texto = truth["texto"].as_str().unwrap();
        let size = ls.iter().map(|l| l["size"].as_f64().unwrap()).sum::<f64>() / ls.len() as f64;
        let e = Caja::nueva(ls[0]["x"].as_f64().unwrap(), ls[0]["y"].as_f64().unwrap(), "Montserrat", 400, size, "#1D2433", 0.0, texto);
        let t0 = std::time::Instant::now();
        let r = match if sin_motor { tm::run(&src, &e, &cat, 0.97, 3) } else { recrear_texto::motor::run(&src, &e, &cat, 0.002) } { Ok(r) => r, Err(er) => { eprintln!("{n}: ERROR {er}"); res.push(json!({"n": n, "err": er})); continue; } };
        let ms = t0.elapsed().as_millis();
        let s = &r.s; let k = s.k; let back = |x: f64, y: f64| [(x - s.w as f64 / 2.0) / k + s.cxl, (y - s.h as f64 / 2.0) / k + s.cyl];
        let fwd = |x: f64, y: f64| [s.w as f64 / 2.0 + k * (x - s.cxl), s.h as f64 / 2.0 + k * (y - s.cyl)];
        // el techo: la configuración verdadera, medida igual
        let tl: Vec<Letra> = ls.iter().filter_map(|l| { let fam = cat.familia(l["fam"].as_str().unwrap())?.clone(); let st = Estilo { fam, wt: l["wt"].as_u64().unwrap() as u16, it: l["it"].as_bool().unwrap_or(false) };
            let [x, y] = fwd(l["x"].as_f64().unwrap(), l["y"].as_f64().unwrap()); let m = l["m"].as_array().map(|m| [0, 1, 2, 3].map(|i| m[i].as_f64().unwrap()));
            Some(tm::letra(l["c"].as_str().unwrap(), 0, st, l["size"].as_f64().unwrap() * k, x, y, m)) }).collect();
        let techo = if tl.len() == ls.len() { tm::score(s, &tl) } else { f64::NAN };
        let cmp: Vec<Value> = ls.iter().enumerate().map(|(i, t)| { let sl = &r.ls[i.min(r.ls.len() - 1)]; let [x, y] = back(sl.x, sl.y); let (tf, tw, ti) = (t["fam"].as_str().unwrap(), t["wt"].as_u64().unwrap() as u16, t["it"].as_bool().unwrap_or(false));
            let fam_ok = sl.st.fam.nombre == tf;
            json!({"c": t["c"], "verdad": format!("{tf} {tw}{}", if ti { " i" } else { "" }), "medida": format!("{} {}{}", sl.st.fam.nombre, sl.st.wt, if sl.st.it { " i" } else { "" }), "fam_ok": fam_ok, "todo_ok": fam_ok && sl.st.wt == tw && sl.st.it == ti,
                "d_wt": sl.st.wt as i64 - tw as i64, "d_tam": ((sl.size / k - t["size"].as_f64().unwrap()) * 1000.0).round() / 1000.0, "d_x": ((x - t["x"].as_f64().unwrap()) * 1000.0).round() / 1000.0, "d_y": ((y - t["y"].as_f64().unwrap()) * 1000.0).round() / 1000.0,
                "encaje": (r.per.get(i).copied().unwrap_or(0.0) * 10000.0).round() / 100.0}) }).collect();
        let o = json!({"n": n, "encaje": (r.sc * 10000.0).round() / 100.0, "techo": (techo * 10000.0).round() / 100.0, "ruido": s.floor, "partida": (r.sc0 * 10000.0).round() / 100.0, "ms": ms, "K": k, "desenfoque": s.sg,
            "familias_ok": format!("{}/{}", cmp.iter().filter(|q| q["fam_ok"] == true).count(), cmp.len()), "exactas": format!("{}/{}", cmp.iter().filter(|q| q["todo_ok"] == true).count(), cmp.len()), "tira": r.uni.as_ref().map(|u| format!("{} {}", u.c.fam.nombre, u.p.wt)), "letras": cmp});
        std::fs::write(dir.join("resultado.json"), serde_json::to_string_pretty(&o).unwrap()).unwrap();
        eprintln!("{n}: encaje {} % (techo {} %, partía de {} %), familias {}, exactas {}, {ms} ms, desenfoque {:.2}", o["encaje"], o["techo"], o["partida"], o["familias_ok"], o["exactas"], s.sg);
        for q in o["letras"].as_array().unwrap() { eprintln!("   {}  verdad {:22} medida {:22} Δgr {}  Δtam {}  Δx {}  Δy {}  {} %", q["c"].as_str().unwrap(), q["verdad"].as_str().unwrap(), q["medida"].as_str().unwrap(), q["d_wt"], q["d_tam"], q["d_x"], q["d_y"], q["encaje"]); }
        res.push(o);
    }
    std::fs::write(out.join("resumen.json"), serde_json::to_string_pretty(&res).unwrap()).unwrap();
}
