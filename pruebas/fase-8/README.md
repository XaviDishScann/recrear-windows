# Fase 8: lotes y QR (rama `gpu-fase5`)

Código en `codigo/lotes` (crate `recrear-lotes`). Cada parte se compara con las funciones de la
app web ejecutadas en Node con el mismo JavaScript. Criterio: mismo resultado, o el mismo error
con el mismo mensaje.

| Parte | Funciones de la web | Casos | Resultado |
|---|---|---|---|
| QR | `QRX` (qrx_node.js) | 1104 de `tests/qr_paridad` | iguales (módulos, versión y máscara) |
| QR: capacidad, versión fija, trazado y texto | `capacity`, `versionFor`, `pathD`, `n4`, `qrText` | 703 vectores | iguales |
| Leer CSV y JSON | `lotText`, `lotCSVRows`, `lotSep`, `lotJSONRows`, `lotTable`, `lotRead` | 161 + los 4 de `tests/corpus/lotes` | iguales, incluidos 83 errores con el mensaje de V8 |
| Leer Excel | `lotUnzip`, `lotXLSX` | 31 libros + 96 alterados | iguales con XML bien formado; los 25 con XML roto quedan para comprobar en Chrome |
| Conectar y nombrar | `lotNorm`, `lotAuto`, `lotTxtOk`, `lotCol`, `lotTf`, `lotVal`, `lotData`, `lotName`, `lotParseRange`, `lotRangeText` | 1980 vectores | iguales |

Rarezas de JavaScript imitadas: orden de las claves de un objeto (las numéricas primero),
propiedades heredadas de `Object.prototype` (`{{toString}}` da el texto de la función),
`__proto__` descartado al aplanar, codificaciones (UTF-16 con BOM, UTF-8 estricto, si no
Windows-1252), `Number()`, `toPrecision(15)`, fechas de Excel en UTC (también 1904), el inflate
de pako (copia de zlib: un trozo cortado da lo que salga), los mensajes de `JSON.parse` de V8 y
los de `DataView`.

Diferencias que quedan, todas en entradas absurdas:

- Una variable llamada `__proto__` contamina `Object.prototype` en la web; aquí se ignora.
- Un JSON anidado más de unos 3600 niveles: la web falla por la pila en un punto que depende
  del estado del navegador; aquí el límite es fijo.
- Cadenas con suplentes UTF-16 sueltos (solo posibles con `\ud800` en un JSON): aquí son U+FFFD.
- XML mal formado dentro de un .xlsx: aquí se usa lo leído hasta el primer error, como Chrome,
  sin comprobar todavía con Chrome.

## Generar el lote: QR en la plantilla, PDF por registro y revisión (21-12-2026)

En la app (panel «Lotes» de «Editar texto»):

- **QR en la plantilla.** Una caja cuyo texto entero es `{{qr:columna}}` (o `{{qr:https://…?id={{id}}}}`,
  un texto con columnas) se cambia en cada documento por un QR con ese dato (`codigo/lotes/src/qr_lote.rs`,
  con el codificador de la web). El panel lo enseña («✓ QR con {{enlace}}») y conecta sus columnas como las
  demás variables. Reglas: un cuadrado anclado en la esquina de arriba a la izquierda de la caja, de lado el
  lado mayor de la caja; zona de silencio de 4 módulos del color del fondo; módulo de píxeles enteros; **la misma
  versión en todas las filas** (la mayor que necesiten), así que todos los documentos tienen la misma geometría.
  Se dibuja con tramos de píxeles enteros sobre el fondo reconstruido (la caja se vacía), igual en el PNG, el
  SVG y el PDF. Si el módulo baja de 2 px (o de 0,25 mm si el documento tiene resolución), «QR no cabe: …» con
  el porqué. Colores: los de la caja si se distinguen bien; si no, negro sobre blanco.
- **PDF por registro** (`codigo/texto/src/pdf_salida.rs`, el PDF de Skia, que ya venía en las dependencias):
  casillas «PDF» (uno por documento) y «Todo en un PDF» (`lote-completo.pdf`, una página por documento, sin
  guardar todas las escenas en memoria). La página mide lo que el documento a su resolución (96 ppp si no se
  sabe); lo que se ve son trazados vectoriales con los mismos nodos que el PNG; el fondo reconstruido y el QR,
  rectángulos de píxeles enteros (un trazado por pieza: sin rayas al ampliar); **el texto es texto de verdad**
  (se puede seleccionar, copiar y buscar): los mismos glifos en las mismas posiciones que el PNG, con la fuente
  incrustada (Skia solo incrusta lo que permite la licencia; si una cara no se puede cargar, va su dibujo y el
  aviso del lote lo dice). También en «Exportar» → «PDF (.pdf)».
- **Revisión antes de generar.** «Generar N documentos…» revisa primero todas las filas, sin parar en la
  primera: textos que no caben (cuántos px sobran), que se reducen (a qué %), QR que no cabe y variables vacías
  (en paralelo y sin reconstruir el fondo: rápido). Si hay problemas, el panel dice «N de M filas con problemas»,
  enseña la lista y ofrece «Generar las que caben (K)»; todo queda en `informe-lote.txt` (también lo que no se
  pudo hacer al generar).

| Prueba | Qué comprueba | Resultado (Linux, 21-12) |
|---|---|---|
| `cargo test --release --lib` en `codigo/lotes` (6 de QR) | marcador `{{qr:…}}`, módulo y cabida, versión común, tramos = módulos × m², colores; el QR dibujado lo lee **rqrr** con su dato (también UTF-8) | 6 de 6 |
| `codigo/app/tests/pdf_lote.rs` (sin Tesseract) | recrea una imagen hecha en la prueba, le pone una caja de texto y un QR y saca un PDF de 2 páginas: páginas y tamaño en puntos; abierto otra vez con el lector de PDF de la app (hayro), como el PNG y **el QR píxel a píxel**; el QR de cada página lo lee rqrr; el texto sale al leer la capa de texto del PDF; el QR del SVG, píxel a píxel con resvg | bien en 0,5 s: 0,013 % de píxeles a más de 48 niveles del PNG (bordes suavizados del texto), QR 0 píxeles distintos, texto «Recrear 2027 · Peña» seleccionable |
| `codigo/app/tests/texto.rs` (ventana, factura) | `{{fecha}}` y `{{qr:enlace}}` con 4 filas (una larguísima): la revisión marca la fila 4 («sobran N px») y la lista en `informe-lote.txt`; «Generar las que caben (3)» da PNG, SVG, PDF y `lote-completo.pdf` (3 páginas); cada QR se lee; nada cambia fuera de las dos cajas; cada PDF se abre con el lector de la app, lleva la fecha como texto y se parece al PNG | bien (Linux, sin capturas: `RECREAR_PRUEBA_SIN_CAPTURAS=1`): revisión 0,1 s («3 de 4 filas con problemas»: 2 reducidas al 94 %, la 4 «sobran 910 px»), lote 0,3 s (11 archivos), PDF a 0,6 % de píxeles lejos del PNG |

Falta en esta fase: comparar el dibujo con Chrome 153 (no hay referencia de la web para el PDF ni para el QR
en la plantilla, que la web hacía de otra manera); plantilla, realismo e hilos.
