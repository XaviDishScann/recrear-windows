//! Lee un archivo de datos como la Generación por lotes de la web e imprime el resultado en JSON (para comparar).
use recrear_lotes::datos::{self, Leido};
use serde_json::{json, Value};
fn tabla(t: &datos::Tabla) -> Value { json!({"cols": t.cols, "rows": t.rows.iter().map(|r| r.pares().map(|(k, v)| json!([k, v])).collect::<Vec<_>>()).collect::<Vec<_>>()}) }
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let b = std::fs::read(&a[1]).unwrap_or_default();
    let nombre = a.get(2).cloned().unwrap_or_else(|| a[1].rsplit('/').next().unwrap().to_string());
    let r = match datos::read(&b, &nombre) {
        Err(e) => json!({"err": e}),
        Ok(Leido::Xlsx(h)) => {
            let si = datos::hoja_mayor(&h);
            json!({"kind": "xlsx", "sheets": h.iter().map(|s| json!({"name": s.name, "grid": s.grid})).collect::<Vec<_>>(), "si": si,
                   "t1": tabla(&datos::table(&h[si].grid, true)), "t0": tabla(&datos::table(&h[si].grid, false))})
        }
        Ok(Leido::Json(t)) => json!({"kind": "json", "t": tabla(&t)}),
        Ok(Leido::Csv(t)) => {
            let s = datos::sep(&t);
            let g: Vec<Vec<Option<String>>> = datos::csv_rows(&t, s).into_iter().map(|r| r.into_iter().map(Some).collect()).collect();
            json!({"kind": "csv", "text": t, "sep": s.to_string(), "t1": tabla(&datos::table(&g, true)), "t0": tabla(&datos::table(&g, false))})
        }
    };
    println!("{}", serde_json::to_string(&json!({"p": a[1], "r": r})).unwrap());
}
