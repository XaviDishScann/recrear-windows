# Fase 1 de benchmarks de texto: OTR, TextEdit y WhatFontIs

Pedida por Xavi el 19-12-2026 («Empezar fase 1»), tras la investigación de `../INVESTIGACION.md`. Tres pruebas
reales y exigentes, cada una sobre lo que la app hace de verdad (el mismo camino que la ventana: recrear con la
corrección exacta, «Editar texto», cambiar o borrar líneas):

| Prueba | Qué mide | Datos (revisión fija) | Licencia de los datos |
|---|---|---|---|
| OTR (Overlay Text Removal, ACM MM 2025) | borrar texto superpuesto a fotos y reconstruir lo de detrás, frente a la foto limpia real | cyberagent/OTR `8eaa0998` | CC BY 4.0 (fotos de MS-COCO y Open Images) |
| TextEdit (opencompass, 2026) | cambiar un texto por otro en carteles, anuncios y escenas reales (2.148 casos editados a mano) | opencompass/TextEdit `9ac3f14d` | MIT (las imágenes son de terceros) |
| WhatFontIs-Bench v2 (2026) | reconocer la fuente en fotos de texturas, escenas y objetos | whatfontis/WhatFontIs-Bench `dc745678` | CC BY 4.0 (fondos CC0) |

**Nada de estos datos se sube al repositorio ni va dentro de la app**: solo los scripts que eligen la muestra y miden,
y las cifras. Los datos son solo datos: se leen, nunca se ejecutan. Entrenamiento y reserva se miden por separado y
solo se afina mirando entrenamiento.

## Cómo se repite

Con los datos bajados (huggingface_hub, revisiones de arriba) y los binarios de `codigo/texto` en release:

```
python3 -I otr_preparar.py OTR/data SALIDA_OTR --n 100        # OTR-easy y OTR-hard → reserva; train → entrenamiento
python3 -I textedit_preparar.py META DATOS SALIDA_TE           # 12 por categoría; reserva por CRC32 del id
python3 -I wfi_preparar.py WFI FUENTES SALIDA_WFI              # las fuentes que trae la app; reserva por familia
RECREAR_VARIANTES="sin=RECREAR_SIN_DETECTOR_NN+RECREAR_SIN_RELLENO_NN+RECREAR_SIN_HUECO_DETECTOR;parches=RECREAR_SIN_RELLENO_NN;=" \
  prueba_edicion FUENTES TESSDATA SALIDA_OTR RES_OTR            # la misma recreación, editada en tres variantes
python3 -I otr_medir.py SALIDA_OTR RES_OTR [--salida x.json]    # y RES_OTR/sin, RES_OTR/parches
RECREAR_SONDA=sonda_tess RECREAR_TESSDATA=… python3 -I textedit_medir.py SALIDA_TE RES_TE
prueba_fontatlas FUENTES TESSDATA SALIDA_WFI res.jsonl && python3 ../fontatlas/fa_eval.py SALIDA_WFI/muestra.json res.jsonl
```

`sonda_relleno` compara rellenos con la misma máscara (la verdad de OTR) y `sonda_tiempos` mide cada paso.

## Medidas

- **OTR** (frente a la foto limpia, exacta píxel a píxel fuera de las letras): PSNR y SSIM de la imagen y PSNR solo
  en la máscara del texto (con 2 px de margen), pEPs y pCEPs (las de SCUT-EnsText), píxeles cambiados fuera de la
  máscara, parte de las cajas del texto que cubren las líneas borradas, y palabras que Tesseract sigue leyendo.
- **TextEdit**: su protocolo de lectura (`eval_pipeline/classic_metrics_eval.py`, portado tal cual: precisión del
  objetivo, P/R/F1 con las demás líneas, ROI-NED), leyendo con Tesseract en vez de PaddleOCR, así que se compara la
  app con la imagen editada a mano leída igual; más dos propias: 0 píxeles cambiados fuera de la línea tocada y si
  en la zona tocada se lee el texto nuevo.
- **WhatFontIs**: su medida oficial, la familia acertada (en cualquier grosor), y además identidad exacta y texto.

## Lo que la prueba encontró y se arregló (con la medida que lo demuestra)

1. **El texto con contorno o sombra sobre fotos no se encontraba** (Tesseract no lo ve: «Evil Gnome», «Bacon and
   hat»). Nuevo detector de texto PP-OCRv5 mobile det (ONNX oficial de PaddlePaddle, Apache-2.0, 4,8 MB) en Rust puro
   con tract (`detector_nn.rs`); lo que encuentra lo lee el segundo lector.
2. **Tras «Editar texto», la siguiente recreación iba hasta 10 veces más lenta**: tract deja sucia la mitad alta de
   los registros YMM (sin VZEROUPPER) y el código SSE posterior paga en cada instrucción. Una recreación de 62 s
   pasaba de 10 min; ahora 63 s (`lector_nn::limpiar_avx`).
3. **Reconstruir el fondo copiando parches deja manchas en fotos**. Nuevo relleno con MI-GAN (Picsart AI Research,
   MIT, 28 MB) en lo que tiene dibujo o textura (`relleno_nn.rs`); lo liso sigue con la continuación armónica.
   Con la misma máscara (107 casos de OTR): MI-GAN gana en el 84 %, +1,8 dB de mediana en la zona del texto
   (OTR-hard: 97 % y +2,9 dB).
4. **Una línea borrada podía dejar sus letras a la vista** si el ajuste de la fuente fallaba (letras blancas con
   contorno: el hueco caía encima del texto). Ahora el hueco incluye lo que el detector marca como texto en la caja.
5. LaMa (big-lama, 208 MB) no carga en tract (su transformada de Fourier calcula matrices a partir de formas); haría
   falta convertirlo aparte. Con MI-GAN ganando así, queda para más adelante.

## Resultados

### OTR, afinado (solo entrenamiento: 40 fotos del conjunto «train», las mismas recreaciones en todas las variantes)

| medida | app de antes | detector + hueco del detector siempre + parches | ídem + MI-GAN | **detector + hueco del detector si el ajuste falla + parches** | ídem + MI-GAN |
|---|---|---|---|---|---|
| parte de las cajas del texto borrada | 0,42 | 0,89 | 0,89 | **0,89** | 0,89 |
| PSNR en el texto, mediana | 12,12 dB | 14,12 | 13,31 | **15,13** | 14,76 |
| PSNR en el texto, media | 12,66 dB | 15,21 | 14,75 | **16,11** | 15,43 |
| PSNR de la imagen, media | 25,46 dB | 26,96 | 26,59 | **28,61** | 28,00 |
| SSIM de la imagen | 0,939 | 0,921 | 0,919 | **0,943** | 0,941 |
| pEPs (menos es mejor) | 0,042 | 0,057 | 0,057 | **0,039** | 0,040 |
| casos con el texto mejor que la entrada | 47,5 % | 92,5 % | 87,5 % | **90,0 %** | 80,0 % |

Decisión: el hueco del detector, solo cuando el ajuste de las letras no cubre el núcleo del texto (todo mejora a
la vez: más texto borrado y menos fondo tocado).

Segunda ronda, mismas 40 fotos: lo encerrado por el hueco también es hueco (letras con contorno: «Bears and Birds in
the Hills» dejaba el interior blanco de las letras) y cómo usar MI-GAN:

| variante (todas con detector y hueco condicional) | PSNR en el texto, mediana | media | PSNR imagen | SSIM | pEPs |
|---|---|---|---|---|---|
| app de antes | 12,12 dB | 12,66 | 25,46 | 0,939 | 0,042 |
| + encerrado + parches | 15,10 | 16,30 | 28,76 | 0,943 | 0,039 |
| + encerrado + MI-GAN con las otras líneas por desconocidas | 14,72 | 15,77 | 28,31 | 0,942 | 0,039 |
| **+ encerrado + MI-GAN viendo las otras líneas** | **15,66** | 16,21 | 28,78 | **0,946** | **0,035** |
| + encerrado + MI-GAN solo en trozos finos | 15,34 | 16,18 | 28,65 | 0,942 | 0,039 |
| + encerrado + MI-GAN solo en trozos finos, viendo las otras | 15,24 | 16,31 | 28,80 | 0,943 | 0,039 |

Decisión: MI-GAN viendo las otras líneas (darlas por desconocidas le quitaba el contexto e inventaba). Es lo que hace
ahora la app; la medida final es la de reserva (abajo), que no se miró al afinar.

### OTR, medida final en reserva (OTR-easy y OTR-hard: 80 fotos no vistas al afinar; 5 sin texto visible, fuera)

La app de antes frente a la de ahora (la misma recreación de cada foto, editada con cada una):

| medida | reserva: antes | **reserva: ahora** | OTR-easy: antes → ahora | OTR-hard: antes → ahora |
|---|---|---|---|---|
| casos | 75 | 75 | 36 | 39 |
| parte de las cajas del texto borrada | 0,41 | **0,84** | 0,45 → 0,80 | 0,37 → 0,88 |
| PSNR en el texto, mediana | 11,08 dB | **14,95 dB** | 13,15 → 16,56 | 10,05 → 13,12 |
| PSNR en el texto, media | 11,87 dB | **16,27 dB** | 13,85 → 17,85 | 10,04 → 14,81 |
| PSNR de la imagen, media | 25,01 dB | **29,05 dB** | 28,75 → 32,58 | 21,56 → 25,79 |
| SSIM de la imagen | 0,931 | **0,943** | 0,936 → 0,946 | 0,926 → 0,939 |
| pEPs / pCEPs (menos es mejor) | 0,049 / 0,036 | **0,037 / 0,024** | 0,045 → 0,034 | 0,052 → 0,040 |
| casos con el texto mejor que la entrada | 40,0 % | **89,3 %** | 47,2 → 83,3 % | 33,3 → 94,9 % |
| palabras que Tesseract sigue leyendo (de las que lee en la entrada) | 10,5 % | **1,8 %** | 6,1 → 3,0 % | 16,7 → 0 % |
| 0 px cambiados fuera del texto (con 6 px de margen) | 41,3 % | 29,3 % | 50,0 → 47,2 % | 33,3 → 12,8 % |

(Entrada sin tocar: 9,04 dB de mediana en el texto.) Lo único que empeora es «0 px fuera»: el hueco cubre ahora el
texto entero con su contorno y alguna vez la caja del detector, y lo reconstruido nunca es idéntico al original.

### WhatFontIs-Bench v2 (357 fotos de las 119 familias que trae la app; reserva = familias nunca vistas al afinar)

Medida oficial: la familia acertada (en cualquier grosor). La app de antes (sin detector) frente a la de ahora:

| | n | familia: antes → ahora | texto exacto: antes → ahora |
|---|---|---|---|
| todo | 357 | 46,2 → **48,7 %** | 53,5 → **56,6 %** |
| entrenamiento | 183 | 47,0 → 49,2 % | 56,3 → 59,6 % |
| **reserva** | 174 | 45,4 → **48,3 %** | 50,6 → **53,4 %** |
| fácil / media / difícil | 109 / 85 / 163 | 64,2 → 65,1 / 56,5 → 56,5 / 28,8 → 33,7 % | 71,6 → 77,1 / 68,2 → 72,9 / 37,4 → 50,9 % |
| textura / escena / objeto | 310 / 13 / 34 | 46,1 → 48,4 / 61,5 → 69,2 / 41,2 → 44,1 % | 54,5 → 63,9 / 61,5 → 76,9 / 58,8 → 61,8 % |
| 1-3 / 4-6 / 7+ letras distintas | 117 / 160 / 80 | 35,0 → 34,2 / 53,1 → 53,1 / 48,8 → 61,2 % | 43,6 → 45,3 / 61,2 → 69,4 / 60,0 → 81,2 % |

Cuando el texto se lee bien, la familia exacta acierta el 72-75 %. Es la prueba más dura de las tres y la que más
margen deja: fotos con sombras, brillos, desenfoque y JPEG fuerte («difícil»: un tercio), y textos de 1-3 letras
distintas que el propio benchmark da por ambiguos. La API de WhatFontIs, con 1,2 millones de fuentes, saca 82-88 %; no
es comparable (otro catálogo y otro método), pero marca el listón.

### TextEdit (108 casos: 6 por cada una de las 18 categorías; reserva por CRC32 del id, 55 casos)

Cambiar un texto por otro en carteles, anuncios, portadas y escenas reales, frente a la imagen editada a mano. La app
de antes frente a la de ahora (la misma recreación de cada imagen):

| medida | entrenamiento: antes → ahora | **reserva: antes → ahora** |
|---|---|---|
| encuentra la línea que hay que cambiar | 43,4 → 83,0 % | **40,0 → 81,8 %** |
| el texto nuevo se lee en la zona cambiada (Tesseract, psm 6) | 17,0 → 20,8 % | **27,3 → 38,2 %** |
| ídem en la imagen editada a mano, leída igual (referencia) | 41,5 % | 50,9 % |
| protocolo del benchmark, precisión del objetivo (app / editada a mano) | 0,153 → 0,158 / 0,287 | 0,223 → 0,204 / 0,244 |
| protocolo del benchmark, F1 con las demás líneas (app / editada a mano) | 0,224 → 0,224 / 0,230 | 0,262 → 0,237 / 0,200 |
| 0 px cambiados fuera de la línea (con medio alto de margen) | 24,5 → 34,0 % | 21,8 → 40,0 % |

El protocolo del benchmark lee la imagen entera con Tesseract en lugar de PaddleOCR: con letras de cartel lee mal
incluso la imagen editada a mano (precisión del objetivo 0,24-0,29), así que sus cifras miden sobre todo al lector y
se comparan app frente a editada a mano. Lo que sí separa: encontrar la línea se duplica (detector) y el texto nuevo
se lee más a menudo en su sitio. 18 de los 108 casos son WebP: la herramienta de prueba usa el abridor del núcleo, que
no lee WebP (la app sí, con su módulo de formatos), y se pasaron a PNG sin pérdida.

Dónde falla aún (mirado a mano): la tipografía del texto nuevo en letras de cartel con efectos (pincel, contorno,
sombra) no siempre es la original (no está entre las 215 familias o el ajuste elige otra), y 6 rótulos muy estilizados
(«FRINGE», «CASINO») no se leen.
