use recrear_nucleo::jssort;
use std::io::BufRead;
#[derive(Clone)] struct O { frac: f64, n: f64, i: usize }
fn main() {
    let ruta = std::env::args().nth(1).unwrap_or("/tmp/work/sorttest/cases.jsonl".into()); let f = std::fs::File::open(&ruta).unwrap();
    let (mut ok, mut bad) = (0, 0);
    for line in std::io::BufReader::new(f).lines() {
        let v: serde_json::Value = serde_json::from_str(&line.unwrap()).unwrap();
        let k = v["k"].as_i64().unwrap();
        let mut arr: Vec<O> = v["inp"].as_array().unwrap().iter().enumerate().map(|(i, p)| O { frac: p[0].as_f64().unwrap(), n: p[1].as_f64().unwrap_or(f64::NAN), i }).collect();
        match k { 0 => jssort::sort_by(&mut arr, |a, b| { let d = a.frac - b.frac; if d != 0.0 && !d.is_nan() { d } else { a.n - b.n } }),
                  1 => jssort::sort_by(&mut arr, |a, b| b.frac - a.frac),
                  _ => jssort::sort_by(&mut arr, |a, b| a.n - b.n) }
        let res: Vec<usize> = v["res"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap() as usize).collect();
        if arr.iter().map(|o| o.i).collect::<Vec<_>>() == res { ok += 1 } else { bad += 1; if bad < 15 { if res.len() < 6 { println!("k={} inp={} got={:?} exp={:?}", k, v["inp"], arr.iter().map(|o| o.i).collect::<Vec<_>>(), res); } } }
    }
    println!("orden de V8: {} iguales, {} distintos", ok, bad);
}
