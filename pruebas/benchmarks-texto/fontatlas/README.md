# FontAtlas-100K con la app nativa (fase 4)

- Muestra: 3000 imágenes de FontAtlas-100K (CC BY 4.0), 30 por cada una de sus 100 familias, semilla 2026.
  Entrenamiento o reserva según el CRC32 del id (par = entrenamiento). Nada se ajustó mirando la reserva.
- Catálogo: las 114 familias de la web y 35 más libres (OFL) que usa FontAtlas, de @fontsource. Ninguna de pago.
- Binario: prueba_fontatlas (código en el repositorio, codigo/texto/src/bin). «base» es el método de la web;
  «af» añade la criba de todas las caras (recta y cursiva) y el afinado al subpíxel.
- Medida: fa_medir.py → resultado_3000.json.

| | entrenamiento | reserva |
|---|---|---|
| Identidad exacta (familia + grosor + cursiva), af | 88,78 % | 89,02 % |
| Identidad exacta, método de la web | 41,22 % | 42,78 % |
| Familia, af | 89,85 % | 90,35 % |
| Grosor, af | 93,12 % | 93,08 % |
| Cursiva, af | 97,80 % | 97,60 % |
| Cuerpo ±2 %, af | 86,51 % | 87,82 % |
| Texto exacto | 88,84 % | 88,56 % |

Con el texto bien leído la identidad es del 94,8 %. Las confusiones más repetidas son tipografías casi idénticas
(Heebo/Roboto, Noto Sans/Open Sans, Nunito Sans/Nunito).

## Con el segundo lector (19-12-2026): FontAtlas 300

Una de cada 10 imágenes de la muestra de 3000 (156 entrenamiento, 144 reserva), catálogo de 215 familias de la app.
Medida: fa_eval.py (identidad = familia + grosor + cursiva exactos).

| | antes (solo Tesseract) | con PP-OCRv5 + arbitraje por el dibujo + línea sola |
|---|---|---|
| identidad exacta, entrenamiento / reserva | 91,0 / 93,1 % | **94,9 / 95,8 %** |
| texto exacto, entrenamiento / reserva | 91,7 / 93,8 % | **98,1 / 99,3 %** |
| identidad con el texto bien leído | 97,1 % | 95,9 % |

Archivos: resultado_300_antes.txt, resultado_300_lector_nn.txt, salida_nativa_300_lector_nn.jsonl.
Hallazgo: en algunas familias la etiqueta de FontAtlas no es la versión de la fuente que trae la app (Google Fonts las
rehízo como variables): su Yanone Kaffeesatz 400 la dibuja 4 veces mejor nuestra 600 que nuestra 400, y su Cormorant
Garamond 400, 3,5 veces mejor nuestra 600. Esos casos cuentan como fallo en la cifra estricta.

## FontAtlas 3000 con el segundo lector (19-12-2026)

La muestra completa de 3000 (1497 entrenamiento, 1503 reserva), catálogo de 215 familias, binario de main (PP-OCRv5 +
arbitraje por el dibujo + línea sola). Resultado: resultado_3000_lector_nn.txt; salida: salida_nativa_3000_lector_nn.jsonl.

| | antes (149 familias, solo Tesseract) | ahora |
|---|---|---|
| identidad exacta, entrenamiento / reserva | 88,78 / 89,02 % | **94,3 / 93,5 %** |
| texto exacto, entrenamiento / reserva | 88,84 / 88,56 % | **97,6 / 97,0 %** |
| identidad con el texto bien leído | 94,8 % | 95,1 % |

Las confusiones más repetidas son el mismo diseño con otro nombre: Lato → Carlito (Carlito sale de Lato), Archivo Black
→ Archivo 900, Heebo ↔ Roboto (Heebo lleva las latinas de Roboto), Open Sans ↔ Noto Sans (Noto Sans sale de Open Sans),
Nunito Sans → Nunito. 11 imágenes de 3000 siguen sin leerse.
