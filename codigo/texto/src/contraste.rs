//! Comparación local de muestras transcritas. La evidencia de cada recorte es
//! el error relativo del dibujo, nunca una probabilidad de acertar el nombre.
use crate::{afinar, fuentes::Catalogo, lienzo::Img, ocr};

#[path = "contraste/medida.rs"]
mod medida;
pub use medida::Medida;

#[derive(Clone, Debug)]
pub struct Ajuste {
    pub familia: String,
    pub peso: u16,
    pub cursiva: bool,
    /// Error usado para ordenar caras, anterior al ajuste adicional de espaciado.
    pub error: f64,
    /// Geometría medida en la primera muestra. Ausente si falta evidencia.
    pub medida: Option<Medida>,
}

pub fn analizar(cat: &Catalogo, imagen: &Img, letras: &str) -> Result<Vec<Ajuste>, String> {
    let texto = letras.trim();
    let (w, h) = (imagen.w, imagen.h);
    if texto.is_empty() || texto.chars().count() > 160 || texto.chars().any(char::is_control) {
        return Err("Transcribe una sola línea de hasta 160 caracteres.".into());
    }
    if w < 2 || h < 2 || w > 8192 || h > 2048 || w * h > 4_000_000 || imagen.rgba.len() != w * h * 4
    {
        return Err("Ajusta el recorte a una línea de texto.".into());
    }
    let opciones: Vec<_> = ocr::fams_de(&cat.familias)
        .into_iter()
        .filter(|f| {
            let cubre = |wt, it| {
                f.f.cara_estilo(wt, it).is_some_and(|c| {
                    texto
                        .chars()
                        .all(|ch| ch.is_whitespace() || c.tiene(ch as u32))
                })
            };
            f.f.pesos.iter().any(|&w| cubre(w, false))
                || f.f.pesos_it.iter().any(|&w| cubre(w, true))
        })
        .collect();
    if opciones.is_empty() {
        return Err("Ninguna cara local cubre todos los caracteres de esta línea.".into());
    }
    let (w, h) = (w as f64, h as f64);
    let p = ocr::Prop {
        cx: w / 2.0,
        cy: h / 2.0,
        w,
        h,
        text: texto.into(),
        ..Default::default()
    };
    let opc = ocr::OpcFit {
        verify: Some(false),
        ..Default::default()
    };
    let sin_ajuste =
        "No hay suficiente tinta para comparar. Revisa la transcripción y los márgenes.";
    let f = ocr::fit(imagen, &p, texto, &opc, &opciones).ok_or(sin_ajuste)?;
    let mut finalistas = vec![];
    afinar::comparar_en(
        imagen,
        &f,
        &opciones,
        Some([p.cx, p.cy, w, h, 0.0]),
        Some(&mut finalistas),
    )
    .ok_or(sin_ajuste)?;
    let mut filas: Vec<_> = finalistas
        .into_iter()
        .filter(|(fm, w, it, a)| {
            a.rel.is_finite()
                && a.rel >= 0.
                && a.rel < 1.
                && fm.cara_estilo(*w, *it).is_some_and(|c| {
                    texto
                        .chars()
                        .all(|ch| ch.is_whitespace() || c.tiene(ch as u32))
                })
        })
        .map(|(fm, peso, cursiva, a)| Ajuste {
            familia: fm.nombre.clone(),
            peso,
            cursiva,
            error: a.rel,
            medida: fm
                .cara_estilo(peso, cursiva)
                .and_then(|cara| medida::obtener(&a, texto, imagen, &f, &cara.escalada(f.esc))),
        })
        .collect();
    filas.sort_by(|a, b| a.error.total_cmp(&b.error));
    if filas.is_empty() {
        return Err(sin_ajuste.into());
    }
    Ok(filas)
}

/// Solo se compara la misma cara (incluido estilo) presente en todas las listas
/// de finalistas. No se imputa un cero a una muestra ausente. El cuerpo y los
/// espaciados provienen exclusivamente de la primera línea, la que se va a editar.
pub fn combinar(muestras: &[Vec<Ajuste>]) -> Vec<Ajuste> {
    let Some(primera) = muestras.first() else {
        return vec![];
    };
    let mut todas: Vec<_> = primera
        .iter()
        .filter_map(|a| {
            let mut suma = 0.0;
            for lista in muestras {
                let f = lista.iter().find(|f| {
                    f.familia == a.familia && f.peso == a.peso && f.cursiva == a.cursiva
                })?;
                suma += f.error;
            }
            Some(Ajuste {
                error: suma / muestras.len() as f64,
                ..a.clone()
            })
        })
        .collect();
    todas.sort_by(|a, b| a.error.total_cmp(&b.error).then(a.familia.cmp(&b.familia)));
    todas
}

/// Evidencia por línea. Una media baja no puede compensar una línea
/// contradictoria. El umbral es de ajuste, no de probabilidad de identidad.
pub fn compatible(muestras:&[Vec<Ajuste>], candidata:&Ajuste)->bool {
    muestras.len()>=2 && muestras.iter().all(|lista| {
        let Some(a)=lista.first() else{return false};
        a.familia==candidata.familia && a.peso==candidata.peso && a.cursiva==candidata.cursiva
            && a.error<=0.05 && !lista.get(1).is_some_and(|b|b.error-a.error<0.00001)
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn cara(n: &str, peso: u16, error: f64) -> Ajuste {
        Ajuste {
            familia: n.into(),
            peso,
            cursiva: false,
            error,
            medida: None,
        }
    }
    #[test]
    fn no_certifica_por_media_ni_por_empate(){
        let a=cara("A",400,0.01);
        let b=cara("B",400,0.01);
        assert!(!compatible(&[vec![a.clone()]],&a));
        assert!(!compatible(&[vec![a.clone()],vec![cara("A",400,0.08)]],&a));
        assert!(!compatible(&[vec![a.clone()],vec![a.clone(),b]],&a));
        assert!(compatible(&[vec![a.clone()],vec![cara("A",400,0.02)]],&a));
    }
    #[test]
    fn una_segunda_muestra_resuelve_el_empate_sin_mezclar_estilos() {
        let a = vec![
            cara("A", 400, 0.01),
            cara("B", 400, 0.01),
            cara("C", 400, 0.0),
        ];
        let b = vec![
            cara("B", 400, 0.02),
            cara("A", 400, 0.13),
            cara("C", 700, 0.0),
        ];
        let r = combinar(&[a, b]);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].familia, "B");
        assert!((r[0].error - 0.015).abs() < 1e-9);
        assert!(combinar(&[]).is_empty());
        assert!(combinar(&[vec![cara("x", 400, 0.0)], vec![]]).is_empty());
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
}
