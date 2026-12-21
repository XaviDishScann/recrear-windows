//! Comparación ciega del panel sobre líneas renderizadas fuera del motor.
//! Ver pruebas/precision-adaptativa/fuentes para los datos y la reproducción.
use super::*;
use serde_json::{Value, json};
use std::{collections::HashSet, env, fs, path::PathBuf};

#[test]
#[ignore = "Necesita la muestra externa y sus fuentes"]
fn precision_tipografica() {
    let raiz = PathBuf::from(env::var_os("RECREAR_MUESTRA_ESPACIADO").unwrap())
        .canonicalize()
        .unwrap();
    let salida = env::var_os("RECREAR_INFORME_ESPACIADO").unwrap();
    let rutas: Vec<_> =
        env::split_paths(&env::var_os("RECREAR_DIRECTORIOS_ESPACIADO").unwrap()).collect();
    let cat = Catalogo {
        familias: Catalogo::de_carpetas(&rutas),
    };
    let casos: Vec<Value> =
        serde_json::from_slice(&fs::read(raiz.join("muestra.json")).unwrap()).unwrap();
    assert!(!casos.is_empty() && !cat.familias.is_empty());
    let mut usados = HashSet::new();
    let mut resultados = vec![];
    for caso in casos {
        let ruta = raiz
            .join(caso["archivo"].as_str().unwrap())
            .canonicalize()
            .unwrap();
        assert!(
            ruta.starts_with(&raiz) && usados.insert(ruta.clone()),
            "Ruta repetida o ajena a la serie"
        );
        let img = recrear_nucleo::entrada::abrir_archivo(&ruta).unwrap();
        let cmp = analizar(
            &cat,
            &Img {
                w: img.w,
                h: img.h,
                rgba: img.rgba,
            },
            caso["texto"].as_str().unwrap(),
        );
        let candidatos = cmp.as_deref().unwrap_or_default();
        let primero = candidatos.first().map(|a| {
            let empate = candidatos
                .get(1)
                .is_some_and(|b| (a.error - b.error).abs() < 1e-5);
            let geometria = a.medida.map(|m| {
                json!({
                    "cuerpo": m.cuerpo,
                    "espaciado": m.espaciado,
                    "espacios": m.espacios,
                    "tracking": m.tracking,
                })
            });
            json!({
                "familia": a.familia,
                "peso": a.peso,
                "cursiva": a.cursiva,
                "empate": empate,
                "error": a.error,
                "geometria": geometria,
            })
        });
        resultados.push(json!({
            "original": caso,
            "prediccion": primero,
            "aviso": cmp.err(),
        }));
    }
    serde_json::to_writer_pretty(
        fs::File::create_new(salida).unwrap(),
        &json!({"catalogo":cat.familias.len(),"casos":resultados}),
    )
    .unwrap();
}

#[test]
fn dos_muestras_conservan_solo_la_geometria_de_la_activa() {
    let fila = |medida| Ajuste {
        familia: "Prueba".to_owned(),
        peso: 700,
        cursiva: true,
        error: 0.01,
        medida,
    };
    let m = Some(Medida {
        cuerpo: 24.,
        espaciado: 0.6,
        tracking: 25.,
        espacios: 2.,
    });
    assert_eq!(combinar(&[vec![fila(m)], vec![fila(None)]])[0].medida, m);
    assert!(
        combinar(&[vec![fila(None)], vec![fila(m)]])[0]
            .medida
            .is_none()
    );
}
