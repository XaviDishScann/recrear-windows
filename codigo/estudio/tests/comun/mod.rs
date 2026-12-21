use recrear_texto::{editable::EscenaDoc, fuentes::Catalogo};
use std::sync::Arc;

pub fn vacia() -> EscenaDoc {
    EscenaDoc {
        w: 420.0,
        h: 144.0,
        background: "#FFFFFF".into(),
        piezas: vec![],
        cajas: vec![],
        doc: None,
        orig: None,
        masc: Default::default(),
        pend: vec![],
        n_fondo: 0,
        prob_texto: None,
    }
}

// En CI se exige el mismo catálogo que lleva el instalador. Para pruebas locales sin
// ese catálogo usamos tres familias instaladas, sin redistribuir sus archivos.
pub fn fuentes() -> Arc<Catalogo> {
    let familias = if let Some(dir) = std::env::var_os("RECREAR_FUENTES") {
        let cat = Catalogo::cargar(std::path::Path::new(&dir));
        ["Arimo", "Tinos", "Montserrat"]
            .iter()
            .map(|f| cat.familia(f).unwrap_or_else(|| panic!("falta {f} en RECREAR_FUENTES")).clone())
            .collect()
    } else {
        Catalogo::sistema()
            .into_iter()
            .filter(|f| f.cara(400).is_some_and(|c| "AV 18 ñ 2026 2025 00-9".chars().all(|ch| c.tiene(ch as u32))))
            .take(3)
            .collect::<Vec<_>>()
    };
    assert_eq!(familias.len(), 3, "ejecutar con RECREAR_FUENTES");
    Arc::new(Catalogo { familias })
}
