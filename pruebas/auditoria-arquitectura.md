# Recrear para Windows · Auditoría de arquitectura y métricas

**Corte del 21 de diciembre de 2026 · `0901855334662f0597bc8cf3204afc816b4e3fe4` · app 0.5.0.** La revisión combina lectura del código de ese corte, recuentos repetidos sobre salidas guardadas y resultados publicados en revisiones anteriores. Las cifras históricas requieren otra ejecución para certificar un binario nuevo.

## Qué demuestra una recreación idéntica

La app compara los canales RGB de la imagen abierta, con las transparencias compuestas sobre blanco, a su resolución de trabajo. La capa «Corrección exacta» cubre las diferencias y los bordes con tramos del color original. Incluso sin formas recuperadas, `solo_correccion` puede dar cero diferencias. El texto que aún no se ha tocado conserva el dibujo original. **La prueba decisiva para editar llega al sustituirlo**, cuando se tienen que reproducir su tipografía, posición y fondo.

En la [línea base](../prueba/linea-base.json) de `539f1d8`, **4 de 14 imágenes** superan el 96 % de píxeles RGB idénticos con las formas solas. La mediana por imagen es 76,15 %, con un intervalo observado de 0,60 % a 99,80 %. El mínimo corresponde a `controlnet_pajaro.png`. Un solo nivel de diferencia en un canal cuenta como error.

## Flujo de la aplicación

| Componente | Función en el corte auditado | Implicación para las pruebas |
|---|---|---|
| [Ventana](../codigo/app/src/app.rs) y [operaciones](../codigo/app/src/trabajo.rs) | egui y eframe sobre wgpu. La ventana recibe por canales los resultados de tareas en segundo plano. Guarda por separado recreación, sesión de texto, Estudio y vista pintada. | Tras editar, la cabecera consulta la recreación inicial para declarar «idéntica». Ctrl+S puede exportar el SVG anterior mientras Estudio sigue abierto. Conviene comparar el archivo reabierto con la vista vigente. |
| [Lectores](../codigo/nucleo/src/entrada.rs) y [formatos de escritorio](../codigo/app/src/formatos.rs) | PNG, JPEG, TIFF y PSD en el núcleo. WebP, GIF, BMP, ICO, SVG y PDF en la app. Una página PDF se dibuja hasta 200 ppp. | La ventana pasa el mapa de píxeles a OCR. La [extracción de tramos y fuentes del PDF](../codigo/texto/src/bin/prueba_fuentes.rs) está probada aparte. Integrarla permitiría aprovechar el texto digital antes de recurrir a OCR. |
| [Núcleo](../codigo/nucleo/src/nucleo.rs) y [precisión](../codigo/nucleo/src/precision.rs) | Obtiene paleta, regiones y contornos. Skia dibuja las piezas. El motor fiel admite afinado y texto. Puede recurrir al motor anterior o a corrección sola. | Registrar el motor efectivo, cuántas piezas produjo y qué proporción del lienzo cubren las correcciones. En modo afinado, la base auditada calcula `nota_formas` antes de mover los nodos. |
| [Texto](../codigo/texto/src/sesion.rs) y [fondo](../codigo/texto/src/fondo.rs) | Tesseract y PP-OCRv5, ajuste tipográfico y armonización por documento, cajas editables y reconstrucción de fondo. | [App](../codigo/app/Cargo.lock) fija tract 0.21.10 y [Texto](../codigo/texto/Cargo.lock) y [Estudio](../codigo/estudio/Cargo.lock) 0.21.21. Según el [registro técnico](../traspaso/README.md), MI-GAN falla la autoprueba en la app y se usan parches. Repetir la prueba de fondo dentro del programa distribuido. |
| [Estudio](../codigo/estudio/src/escena.rs) y [lienzo](../codigo/estudio/src/lienzo.rs) | Selección, grupos, transformaciones, inspector, historial y repintado por zonas. | El dibujo de texto en Estudio usa `cara_de_it` y omite la escala horizontal de la caja. El repintado parcial y el completo pueden coincidir entre sí aunque ambos dibujen el mismo ancho equivocado. |
| [Lotes](../codigo/lotes/src/) y [exportación](../codigo/app/src/trabajo.rs) | CSV, JSON y XLSX alimentan PNG y SVG por registro. Existe código QR en la biblioteca. El ZIP usa la escena de recreación inicial. | La [prueba de ventana](../codigo/app/tests/texto.rs) comprueba tres fechas y seis archivos. Quedan la integración de QR en plantilla y la salida PDF por fila. El ZIP no conserva una sesión de Estudio. |
| [GPU](../codigo/gpu/src/enchufe.rs) y [distribución](../.github/workflows/windows.yml) | Comparaciones de píxeles a partir de dos millones de píxeles por defecto, con autoprueba y alternativa en CPU. Binarios básico y AVX2, instalador NSIS y portable. | El [flujo GPU](../.github/workflows/gpu-windows.yml) usa WARP por software. Quedan las mediciones de tiempo y memoria en AMD y Nvidia físicas. |

## Recuentos independientes sobre salidas archivadas

Se repitieron los cálculos sobre los datos publicados, sin volver a ejecutar el OCR. En [FontAtlas](benchmarks-texto/fontatlas/), las 3.000 predicciones de `8135253` tienen identificadores únicos y corresponden a las 3.000 referencias. En [r200g](benchmarks-texto/bateria/r200g_af.json) de `3677a8e`, variante `af`, se cuentan también las líneas omitidas.

| Criterio | Entrenamiento | Reserva |
|---|---:|---:|
| FontAtlas · texto literal | 1.461/1.497 (97,60 %) | 1.458/1.503 (97,01 %) |
| FontAtlas · texto literal y familia, peso y cursiva correctos en todos sus tramos | 1.393/1.497 (93,05 %) | 1.383/1.503 (92,02 %) |
| r200g · líneas detectadas | 256/286 (89,51 %) | 268/309 (86,73 %) |
| r200g · familia y peso entre las detectadas | 225/256 (87,89 %) | 235/268 (87,69 %) |
| r200g · familia y peso sobre todas las líneas | 225/286 (78,67 %) | 235/309 (76,05 %) |
| r200g · texto, familia y peso sobre todas las líneas | 198/286 (69,23 %) | 205/309 (66,34 %) |
| r200g · sustitución válida y cero píxeles cambiados fuera de la zona definida | 77/100 | 68/100 |
| r200g · criterio anterior y fondo sin texto con PSNR ≥ 40 dB | 24/100 | 14/100 |

El [evaluador de r200g](fase-4/bateria/medir.py) amplía la zona de edición con un margen. Evalúa el fondo por separado, frente a una imagen limpia conocida. En reserva, la [tabla de propiedades](benchmarks-texto/bateria/r200g_tabla.txt) registra interletraje 88,1 %, línea base 87,3 %, espaciado 77,2 %, grosor de trazo 73,0 %, distancia de Hausdorff ≤ 0,5 px en 76,4 % e intersección sobre unión ≥ 0,99 en apenas 0,4 %. Las propiedades geométricas usan subconjuntos medibles de entre 225 y 268 líneas. El fondo alcanza 40 dB en 19/100 casos, o 27/100 con precisión máxima.

## Otras mediciones históricas

Los porcentajes de familias y estilos dependen del catálogo de fuentes y del conjunto de líneas que llegó a identificar el lector. Las revisiones que solo contienen informes indican la procedencia de las cifras.

| Fuente y referencia | Entrenamiento | Reserva |
|---|---|---|
| [BOE-ES](benchmarks-texto/fase2/README.md), `dac0889`, Agencia Estatal Boletín Oficial del Estado | 191 líneas limpias, 99,0 % exactas | 436 líneas por pista. Limpia 98,4 % exactas, digital 93,6 %. Familia 99,3 / 84,1 %, peso 99,1 / 52,5 % entre detectadas sin escala horizontal. |
| [Documentos sintéticos y LICA](benchmarks-texto/fase2/README.md), `dac0889` | LICA, 60 diseños, familia 84,0 % | Documentos, 14 páginas por pista, familia 76,2 / 42,9 %. LICA, 60 diseños, familia 72,1 %, cuerpo 79,3 %, color 84,3 %. El resumen principal de LICA excluye los giros y omite espacios al comparar texto. |
| [WhatFontIs y TextEdit](benchmarks-texto/fase1/README.md), informes `03d1360` y `0ede0e8` | Familia en fotos 49,2 %. Sustitución legible 20,8 %. | Familia 48,3 % en 174 fotos. En 55 ediciones se localiza la línea en 81,8 % y se lee el texto nuevo en 38,2 %. El mismo lector acierta 50,9 % en la versión manual. |
| [OTR](benchmarks-texto/fase1/README.md), informe `dc3ac96` | 40 fotos, PSNR mediana en texto 15,66 dB | 75 fotos, 14,95 dB en texto, SSIM global 0,943 y 29,3 % sin cambios fuera de la máscara ampliada. |
| [VDE](benchmarks-texto/vde/resultado.json), 19 dic. | 189 casos, texto correcto 75,1 % | 191 casos, texto correcto 74,35 %. Sustituir 59,32 % y borrar 98,63 %. Solo se hallaron 66/73 cajas de borrado, frente a 72/73 borrados aceptados. Al menos seis aciertos carecen de caja localizada. |
| [GDB](benchmarks-texto/gdb/README.md), pfa17 | Familia 59,1 % | Familia 61,2 %, cuerpo 58,7 %, alineación 62,6 %. |

Otros corpus carecen de partición publicada en sus resúmenes. Los [25 documentos](fase-4/herramientas/cmp_pdoc8.txt) registran 470/582 líneas exactas y 73/85 cambios. En [PureDocBench](benchmarks-texto/puredocbench/README.md), el F1 medio de trigramas pasa de 87,5 % limpio a 66,5 % en degradación real. En [Windows con fuentes instaladas](fase-4/fuentes-sistema/README.md), `c7e7190` identifica 59/80 caras exactas y consigue el mismo dibujo en 77/80. La [coherencia archivada](fase-7/coherencia/coherencia_14.json) de `a20c7ae` confirma 160/160 pasos con igualdad entre repintado parcial y total sobre 14 imágenes.

## Qué exigir a una nueva medición

1. **Cobertura verificable.** En la base, [fase3.py](../prueba/fase3.py) prevé 40 ejecuciones, 16 entradas por dos motores y ocho archivos adicionales. Son nueve tipos distintos, sin PSD. Puede omitir la carpeta de formatos y aceptar otro motor. [windows.py](../prueba/windows.py) tolera referencias faltantes y puede comparar dos ejecuciones básicas. Verificar el inventario, el motor efectivo y los tamaños de ambos búferes. Separar los 2.800 archivos mutados de robustez de las imágenes válidas.
2. **Resultado visible.** En la base, [la prueba de texto](../codigo/app/tests/texto.rs) admite un SVG editable con ≥ 99 % de píxeles a ±16 niveles por canal. En el plano comprueba el oscurecimiento sin exigir el valor nuevo. La prueba neuronal puede terminar con éxito sin cargar el lector. [Comprobar este equipo](../codigo/app/src/comprobar.rs) presenta el fallo de MI-GAN como correcto. Verificar texto, color, píxeles exteriores, reversión y archivo reabierto. Medir también la zona editada sola.
3. **Denominadores completos.** [FontAtlas](benchmarks-texto/fontatlas/fa_eval.py), [BOE](benchmarks-texto/fase2/boe_medir.py) y [LICA](benchmarks-texto/fase2/lica_medir.py) omiten predicciones ausentes. [VDE](benchmarks-texto/vde/vde_medir.py) puede interpretar un error del lector como texto vacío. En r200g el programa principal no invoca `medir_svg` y el filtro `and False` anula la comprobación del texto antiguo. Registrar faltantes, duplicados y datos no finitos. Publicar aciertos sobre el total, además de las tasas entre detectados.
4. **Comparabilidad.** Fijar revisión, versiones de modelos y bibliotecas, fuentes, semillas, particiones y equipo. Usar salidas nuevas para cada variante porque [prueba_fontatlas](../codigo/texto/src/bin/prueba_fontatlas.rs) reanuda por identificador. Ajustar solo con entrenamiento y medir la reserva una vez fijado el cambio. Publicar errores por tipo de entrada, tiempo y memoria junto a las mejoras.
