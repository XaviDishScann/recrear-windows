//! sonda_qr casos.json: recalcula cada caso de tests/qr_paridad/casos.js (salida del codificador de la app web) y dice
//! cuántos salen iguales módulo a módulo, con la misma versión y máscara (o el mismo error).
use recrear_lotes::qr::{encode, Ecc};
fn main() {
    let a = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    let casos: Vec<serde_json::Value> = serde_json::from_str(&a).unwrap();
    let (mut ok, mut mal) = (0, 0);
    for c in &casos {
        let t = c["t"].as_str().unwrap(); let ecc = Ecc::de(c["ecc"].as_str().unwrap()).unwrap();
        let fijo = c.get("fixed").and_then(|v| v.as_u64()).map(|v| v as usize);
        let r = encode(t, ecc, fijo);
        let igual = match (&r, c.get("err")) {
            (Err(e), Some(je)) => e == je.as_str().unwrap(),
            (Ok(q), None) => { let m = q.modules.iter().map(|row| row.iter().map(|&b| if b { '1' } else { '0' }).collect::<String>()).collect::<Vec<_>>().join("|");
                q.version as u64 == c["v"].as_u64().unwrap() && q.mask as u64 == c["mask"].as_u64().unwrap() && m == c["m"].as_str().unwrap() }
            _ => false,
        };
        if igual { ok += 1 } else { mal += 1; if mal <= 5 { eprintln!("DISTINTO {:?} {:?}", &t.chars().take(30).collect::<String>(), c["ecc"]); } }
    }
    println!("iguales {ok} distintos {mal}");
    std::process::exit(if mal > 0 { 1 } else { 0 });
}
