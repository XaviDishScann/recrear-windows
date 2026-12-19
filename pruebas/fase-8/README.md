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

Falta en esta fase: generar los archivos (PDF, PNG, SVG) y la revisión de cada registro
(textos que no caben, QR que no cabe), que dependen del dibujo y necesitan Chrome 153 de
referencia; y plantilla, realismo e hilos.
