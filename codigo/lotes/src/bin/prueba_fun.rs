//! Compara las funciones de conectar y nombrar con los resultados de la web (fun.json, hecho con fun.js).
use recrear_lotes::datos::{self, Dato, Mapa, Nombre, Opciones};
use recrear_lotes::js::{self, Obj};
use serde_json::{json, Value};
use std::collections::HashMap;
fn fila(v: &Value) -> Obj<String> { let mut o = Obj::nuevo(); for p in v.as_array().unwrap() { o.pon(p[0].as_str().unwrap().into(), p[1].as_str().unwrap().into()); } o }
fn mapa(v: &Value) -> Mapa { let s = |k: &str| v.get(k).and_then(|x| x.as_str()).map(|x| x.to_string()); Mapa { kind: s("kind").unwrap_or_default(), col: s("col"), txt: s("txt"), tf: s("tf") } }
fn mapa_json(m: &Mapa) -> Value { let mut o = serde_json::Map::new(); o.insert("kind".into(), json!(m.kind)); if let Some(c) = &m.col { o.insert("col".into(), json!(c)); } if let Some(t) = &m.txt { o.insert("txt".into(), json!(t)); } if let Some(t) = &m.tf { o.insert("tf".into(), json!(t)); } Value::Object(o) }
fn mapas(v: &Value) -> HashMap<String, Mapa> { v.as_object().unwrap().iter().map(|(k, m)| (k.clone(), mapa(m))).collect() }
fn dato_json(d: &Obj<Dato>, out: &mut Vec<u16>) {
    out.push(b'{' as u16);
    for (i, (k, v)) in d.pares().enumerate() { if i > 0 { out.push(b',' as u16); } js::cita(&k.encode_utf16().collect::<Vec<_>>(), out); out.push(b':' as u16);
        match v { Dato::Txt(s) => js::cita(&s.encode_utf16().collect::<Vec<_>>(), out), Dato::Grupo(g) => dato_json(g, out) } }
    out.push(b'}' as u16);
}
fn main() {
    let f: Value = serde_json::from_str(&std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap()).unwrap();
    let mut mal: HashMap<&str, usize> = HashMap::new(); let mut tot: HashMap<&str, usize> = HashMap::new();
    let mut ver = |k: &'static str, ok: bool, msg: String, mal: &mut HashMap<&str, usize>| { *tot.entry(k).or_default() += 1; if !ok { let n = mal.entry(k).or_default(); *n += 1; if *n <= 4 { println!("DISTINTO {k}: {msg}"); } } };
    for c in f["norm"].as_array().unwrap() { let r = datos::norm(c[0].as_str().unwrap()); ver("norm", r == c[1], format!("{c} -> {r:?}"), &mut mal); }
    for c in f["tf"].as_array().unwrap() { let r = datos::tf(c[0].as_str().unwrap(), c[1].as_str().unwrap()); ver("tf", r == c[2], format!("{c} -> {r:?}"), &mut mal); }
    for c in f["range"].as_array().unwrap() { let r = datos::parse_range(c[0].as_str().unwrap(), c[1].as_u64().unwrap() as usize); ver("range", json!(r) == c[2], format!("{c} -> {r:?}"), &mut mal); }
    for c in f["rtext"].as_array().unwrap() { let s: Vec<usize> = c[0].as_array().unwrap().iter().map(|x| x.as_u64().unwrap() as usize).collect(); let r = datos::range_text(&s, c[1].as_u64().unwrap() as usize); ver("rtext", r == c[2], format!("{c} -> {r:?}"), &mut mal); }
    for c in f["txt"].as_array().unwrap() { let cols: Vec<String> = c[1].as_array().unwrap().iter().map(|x| x.as_str().unwrap().into()).collect(); let r = datos::txt_ok(c[0].as_str().unwrap(), &cols); ver("txt", json!(r) == c[2], format!("{c} -> {r:?}"), &mut mal); }
    for c in f["col"].as_array().unwrap() { let r = datos::col(&fila(&c[0]), c[1].as_str().unwrap()); ver("col", json!(r) == c[2], format!("{c} -> {r:?}"), &mut mal); }
    for c in f["val"].as_array().unwrap() { let m = mapa(&c[0]); let r = datos::val(Some(&m), &fila(&c[1])); ver("val", json!(r) == c[2], format!("{c} -> {r:?}"), &mut mal); }
    for c in f["auto"].as_array().unwrap() {
        let vars: Vec<String> = c[0].as_array().unwrap().iter().map(|x| x.as_str().unwrap().into()).collect();
        let cols: Vec<String> = c[1].as_array().unwrap().iter().map(|x| x.as_str().unwrap().into()).collect();
        let r = datos::auto(&vars, &cols, &mapas(&c[2]));
        let rj: serde_json::Map<String, Value> = r.iter().map(|(k, m)| (k.clone(), mapa_json(m))).collect();
        ver("auto", Value::Object(rj.clone()) == c[3], format!("{} {} -> {}", c[0], c[1], Value::Object(rj)), &mut mal);
    }
    let hoy = (f["hoy"][0].as_i64().unwrap() as i32, f["hoy"][1].as_u64().unwrap() as u32, f["hoy"][2].as_u64().unwrap() as u32);
    for c in f["data"].as_array().unwrap() {
        let vars: Vec<String> = c[1].as_array().unwrap().iter().map(|x| x.as_str().unwrap().into()).collect();
        let o = Opciones { missing: c[3]["missing"].as_str().unwrap().into(), fill: c[3]["fill"].as_str().unwrap().into() };
        let (d, miss) = datos::data(&fila(&c[0]), &vars, &mapas(&c[2]), &o);
        let mut u = Vec::new(); dato_json(&d, &mut u); let s = String::from_utf16_lossy(&u);
        ver("data", json!(s) == c[4] && json!(miss) == c[5], format!("{} -> {s} {miss:?}", c[4]), &mut mal);
    }
    for c in f["name"].as_array().unwrap() {
        let vars: Vec<String> = c[1].as_array().unwrap().iter().map(|x| x.as_str().unwrap().into()).collect();
        let o = Opciones { missing: c[3]["missing"].as_str().unwrap().into(), fill: c[3]["fill"].as_str().unwrap().into() };
        let row = fila(&c[0]); let (d, _) = datos::data(&row, &vars, &mapas(&c[2]), &o);
        let head = c[6].as_bool().unwrap();
        let nm = Nombre { pattern: c[4].as_str().unwrap(), safe: c[5].as_bool().unwrap(), head, json: !head, hoy };
        let r = datos::name(0, 3, 120, "pdf", &row, &d, &nm);
        ver("name", json!(r) == c[7], format!("pat={} safe={} head={} -> {r:?} web {}", c[4], c[5], c[6], c[7]), &mut mal);
    }
    let mut ks: Vec<_> = tot.keys().collect(); ks.sort();
    for k in ks { println!("{k}: {} de {} iguales", tot[k] - mal.get(k).copied().unwrap_or(0), tot[k]); }
}
