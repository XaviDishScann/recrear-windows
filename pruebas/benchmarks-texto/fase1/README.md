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

Decisiones: el hueco del detector, solo cuando el ajuste de las letras no cubre el núcleo del texto (todo mejora a
la vez: más texto borrado y menos fondo tocado). MI-GAN de punta a punta queda por detrás de los parches aunque con la
misma máscara (huecos finos con forma de letra) gane: con huecos grandes inventa objetos («Bears and Birds»: osos y
manchas). Siguiente ronda (v10): lo encerrado por el hueco también es hueco (letras con contorno) y variantes de MI-GAN
(sin dar por desconocidas las otras líneas; solo en los trozos finos del hueco).
