//! Compara capacity, versionFor, pathD, n4 y qrText con la web (qrfun.json, hecho con qrfun.js).
use recrear_lotes::datos::{self, Dato};
use recrear_lotes::js::Obj;
use recrear_lotes::qr::{self, Ecc};
use serde_json::{json, Value};
fn dato(v: &Value) -> Obj<Dato> { let mut o = Obj::nuevo(); for (k, x) in v.as_object().unwrap() { o.pon(k.clone(), match x { Value::String(s) => Dato::Txt(s.clone()), Value::Object(_) => Dato::Grupo(dato(x)), _ => unreachable!() }); } o }
fn main() {
    let f: Value = serde_json::from_str(&std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap()).unwrap();
    let mut res = std::collections::BTreeMap::<&str, (usize, usize)>::new();
    let mut ver = |k: &'static str, ok: bool, m: String| { let e = res.entry(k).or_default(); e.0 += 1; if ok { e.1 += 1; } else if e.0 - e.1 <= 3 { println!("DISTINTO {k}: {m}"); } };
    for c in f["cap"].as_array().unwrap() { let r = qr::capacity(c[0].as_u64().unwrap() as usize, Ecc::de(c[1].as_str().unwrap()).unwrap(), c[2].as_str().unwrap()); ver("capacity", json!(r) == c[3], format!("{c} -> {r}")); }
    for c in f["ver"].as_array().unwrap() { let r = qr::version_for(c[0].as_f64().unwrap(), Ecc::de(c[1].as_str().unwrap()).unwrap(), "byte"); ver("versionFor", json!(r) == c[2], format!("{c} -> {r}")); }
    for c in f["path"].as_array().unwrap() {
        let m: Vec<Vec<bool>> = c[0].as_array().unwrap().iter().map(|r| r.as_array().unwrap().iter().map(|b| b.as_bool().unwrap()).collect()).collect();
        let (x, y, md) = (c[1].as_f64().unwrap(), c[2].as_f64().unwrap(), c[3].as_f64().unwrap());
        let a = qr::path_d(&m, x, y, md, &qr::n4); let b = qr::path_d(&m, x, y, md, &qr::fijo4);
        ver("pathD", json!(a) == c[4] && json!(b) == c[5], format!("{} / {}", &a[..a.len().min(80)], c[4].as_str().unwrap().chars().take(80).collect::<String>()));
    }
    for c in f["n4"].as_array().unwrap() { let r = qr::n4(c[0].as_f64().unwrap()); ver("n4", json!(r) == c[1], format!("{c} -> {r}")); }
    for c in f["text"].as_array().unwrap() {
        let d = c[1].as_str().map(|s| dato(&serde_json::from_str::<Value>(s).unwrap()));
        let (t, falta, usa) = datos::qr_text(c[0].as_str().unwrap(), d.as_ref(), c[2].as_bool().unwrap());
        ver("qrText", json!(t) == c[3] && json!(falta) == c[4] && json!(usa) == c[5], format!("{c} -> {t:?} {falta:?} {usa}"));
    }
    for (k, (n, ok)) in res { println!("{k}: {ok} de {n} iguales"); }
}
