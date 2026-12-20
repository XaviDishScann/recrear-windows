//! sonda_doc LINEAS.json... : el análisis del documento (docAnalyze) sobre las líneas medidas que deja sonda_detect con FIT=1,
//! y un .an.json al lado con lo que mide tests/documento.js (líneas, papeles, tramos, variables, relaciones, tipo).
use recrear_texto::analisis::{analizar, Entrada};
use serde_json::{json, Value};
fn main() {
    for f in std::env::args().skip(1) {
        let j: Value = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
        let rows: Vec<Entrada> = j["rows"].as_array().unwrap().iter().map(|r| Entrada { text: r["text"].as_str().unwrap().into(), fam: r["fam"].as_str().unwrap().into(), wt: r["wt"].as_u64().unwrap() as u16,
            size: r["size"].as_f64().unwrap(), sp: r["sp"].as_f64().unwrap(), x: r["x"].as_f64().unwrap(), y: r["y"].as_f64().unwrap(), ang: r["ang"].as_f64().unwrap(), fill: r["fill"].as_str().unwrap().into(),
            conf: r["conf"].as_f64().unwrap(), sc: r["sc"].as_f64().unwrap(), w: r["w"].as_f64().unwrap(),
            p: r["p"].as_array().map(|a| [0, 1, 2, 3, 4].map(|k| a[k].as_f64().unwrap_or(0.0))).unwrap_or([0.0; 5]), bg: r["bg"].as_str().unwrap_or("#FFFFFF").into(), it: r["it"].as_bool().unwrap_or(false) , ws: 0.0, esc: 1.0 }).collect();
        let t = std::time::Instant::now();
        let a = analizar(&rows, j["w"].as_f64().unwrap(), j["h"].as_f64().unwrap());
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        let o = json!({"ms": ms, "type": {"type": a.tipo.r#type, "confidence": a.tipo.confidence, "evidence": a.tipo.evidence, "scores": a.tipo.scores},
            "blocks": a.b.iter().map(|b| json!({"id": b.id, "kind": b.kind, "n": b.lines.len(), "align": b.align})).collect::<Vec<_>>(),
            "order": a.o.iter().map(|&i| a.b[i].id.clone()).collect::<Vec<_>>(),
            "tables": a.t.iter().map(|t| json!({"id": t.id, "rows": t.rows, "cols": t.cols, "header": t.header})).collect::<Vec<_>>(),
            "lines": a.l.iter().map(|l| json!({"i": l.i, "text": l.text, "role": l.role, "spans": l.spans.iter().map(|s| json!({"role": s.role, "value": s.value})).collect::<Vec<_>>(),
                "fam": l.e.fam, "wt": l.e.wt, "size": l.e.size, "fill": l.e.fill, "x": l.e.x, "y": l.e.y, "block": a.b[l.block].id, "cell": l.cell.as_ref().map(|c| json!({"table": format!("t{}", c.table + 1), "col": c.col, "row": c.row}))})).collect::<Vec<_>>(),
            "vars": a.v.iter().map(|v| json!({"name": v.name, "role": v.role, "value": v.value, "n": v.inst.len(), "shared": v.shared})).collect::<Vec<_>>(),
            "rel": a.r.iter().map(|r| json!({"kind": r.kind, "of": r.of, "result": r.result, "pct": r.pct, "round": r.round})).collect::<Vec<_>>()});
        std::fs::write(f.replace(".json", ".an.json"), serde_json::to_string_pretty(&o).unwrap()).unwrap();
        eprintln!("{f}: {} {:.3} ms", a.tipo.r#type, ms);
    }
}
