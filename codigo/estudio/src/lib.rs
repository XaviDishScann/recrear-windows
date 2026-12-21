//! El Estudio nativo de Recrear (fase 7 del plan), sin interfaz: la escena editable, lo que hacen los gestos (elegir,
//! arrastrar, flechas, borrar, texto nuevo, escribir en un texto del documento), deshacer y rehacer exactos, el lienzo
//! pintado por zonas y el porcentaje medido por zonas.
//!
//! Es el editor de index.html (ED, edSnap/edRestore, punteros y teclas) con el lienzo de p20_lienzo.js. La interfaz es
//! nueva y minimalista (codigo/app/src/estudio.rs); lo que tiene que ser igual que en la web es el resultado.
//!
//! - La escena es la `EscenaDoc` de recrear-texto (piezas de la recreación y cajas de texto) más la transformación de cada
//!   pieza movida (`e.t` de la web: dx, dy, sx, sy, giro), guardada aparte por id porque `Pieza` no tiene ese campo.
//! - Lo pintado por partes tiene que ser igual a pintarlo todo de nuevo, y el % por partes igual a medirlo todo
//!   (`Estudio::comprobar`, como tests/coherencia.js).
pub mod escena;
pub mod lienzo;
pub mod svg;

pub use escena::{Alinear, Capa, Estilo, Estudio, Fila, Orden, Ref, T};
