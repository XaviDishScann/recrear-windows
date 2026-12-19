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
