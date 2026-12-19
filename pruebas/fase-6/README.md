# Fase 6: formatos (rama `gpu-fase5`)

Se compara la versión nativa con las funciones de la app web ejecutadas en Node (el mismo
JavaScript que corre en Chrome, sin el navegador). Criterio: mismo resultado byte a byte, o
fallo en los dos.

| Parte | Código | Casos | Iguales | Fallan igual | Otro |
|---|---|---|---|---|---|
| Detección de formato (`fmtSniff`) | `formatos.rs` | 5199 del corpus + 273 hechos a mano | todos | | gzip de varios miembros sin comprobar en Chrome |
| PSD (`fmtPSD`) | `formatos.rs` | 215 | 151 abren | 64 | |
| TIFF (`tiffOpen` con UTIF.js y pako) | `tiff_utif.rs` | 589 | 473 abren | 100 | 16 en que la web se cuelga o se queda sin memoria; aquí fallan |
| JPEG de UTIF.js (pdf.js) suelto | `jpeg_utif.rs` | 265 del corpus + 780 generados y alterados | 371 | 674 | |
| TIFF con JPEG dentro (compresión 6 y 7) | `tiff_utif.rs` + `jpeg_utif.rs` | 429 | 218 abren | 209 | 1 en que la web se cuelga; 1 que pide más de 2 GB de memoria |

Los JPEG generados cubren progresivo, intervalos de reinicio, CMYK y Adobe, gris, submuestreos
4:4:4, 4:2:2, 4:2:0, 1×2 y 4:1:1, tablas de cuantización de 16 bits, calidades 5 a 100,
y versiones cortadas o con bytes cambiados. Los TIFF con JPEG cubren tiras, mosaicos,
JPEGTables aparte, fotométrica YCbCr (6, que UTIF cambia a 2 al decodificar), JPEG antiguo
(compresión 6) con y sin JPEGInterchangeFormat, y sin fotométrica.

## Pendiente en esta fase

- JPEG sin pérdida de los DNG (fotométrica 32803 o 34892) y RAW de cámara (compresión 32767 y
  34713): la web los intenta decodificar; aquí aún se avisa de que no se abren.
- SVG, PDF y los formatos que decodifica Chrome (WebP, GIF, BMP, ICO, AVIF): necesitan los
  resultados de Chrome 153 como referencia.
