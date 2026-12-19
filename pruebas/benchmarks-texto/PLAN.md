# Prueba de edición de texto (fase 4) — plan

Pedido por Xavi el 18-12-2026. Criterio de éxito: si se cambia «2025» por «2026», el resultado debe parecer hecho
así desde el origen, y el texto debe seguir siendo texto editable con su tipografía.

## Fuentes de pruebas (revisadas el 18-12-2026)

| Conjunto | Dónde | Licencia | Tamaño | Estado |
|---|---|---|---|---|
| GDB (GraphicDesignBench) | huggingface.co/datasets/lica-world/GDB | Apache-2.0 | 17 GB (40 tareas) | Descargando las tareas SVG, plantillas y tipografía pequeñas; las de tipografía grandes (≈1,7 GB cada una) en fase 4 |
| FontAtlas-100K | huggingface.co/datasets/bodhisattamaiti/FontAtlas-100K | CC BY 4.0 | 0,32 GB | Descargando entero |
| VDE Bench (arXiv 2602.00122) | huggingface.co/datasets/hongzhuyi/VDEBench (primer autor del artículo) | sin licencia declarada: sólo para medir, nunca dentro de la app | 4,3 GB | En fase 4. arxiv.org está bloqueado desde aquí; el resumen se leyó en Hugging Face |
| OCRGenBench | github.com/NiceRingNode/OCRGenBench → huggingface.co/datasets/PeirongZhang/OCRGenBench | código Apache-2.0, datos «other» | 8,3 GB | Cerrado: pide aceptar condiciones y rellenar un formulario de solicitud en la web de los autores. Eso le toca a Xavi |
| PureDocBench | huggingface.co/datasets/zhihengli-casia/puredocbench | datos CC BY 4.0, código MIT | 37,6 GB | En fase 4, por partes (3 pistas: limpio, digital, real → robustez a degradación) |

Nada de lo descargado se ejecuta: son datos. Se descargan con `descargar.sh` a /tmp/work/bench.

## Matriz de calidad (seis dimensiones)

| Dimensión | Qué se mide | De dónde salen los casos |
|---|---|---|
| Fidelidad tipográfica | familia, peso, estilo; acierto exacto y top-3 | FontAtlas (etiqueta exacta de fuente), GDB typography, sintéticos |
| Geometría tipográfica | kerning, tracking, línea base, interlineado, posición (error en px y en % del cuerpo) | sintéticos con verdad exacta, GDB |
| Sustitución de texto | cambiar el texto sin tocar nada ajeno (píxeles fuera de la caja = 0 cambios) | VDE Bench (1.578 ediciones de texto), sintéticos «2025→2026» |
| Integridad del fondo | quitar el texto sin restos (SSIM/ΔE frente al fondo real en sintéticos) | sintéticos con fondo conocido, GDB |
| Fidelidad vectorial | SVG válido, texto real, fuentes referenciadas o incrustadas | evaluador estructural (abajo) |
| Robustez a degradación | ruido, compresión JPG, giro, escaneo | PureDocBench (pistas digital y real), sintéticos degradados |

## Evaluador estructural de SVG (propio)

Comprueba en cada salida:
1. El texto es `<text>`/`<tspan>` real, no contornos `<path>`.
2. Cada `font-family` está incrustada (`@font-face` con datos) o referenciada a una fuente instalada que existe.
3. No hay `<image>` encima del texto que simule el resultado.
4. No quedan restos del texto antiguo (OCR de la zona tras borrar + diferencia con el fondo).
5. Coordenadas, transformaciones y atributos tipográficos coherentes (caja del texto dentro de la imagen, tamaño > 0, sin NaN).
6. Sobrevive a editar y reexportar: se cambia el texto, se vuelve a exportar y se repiten 1–5.

## Cantidad

Objetivo: 50.000 casos (10.000 por área). Los casos sintéticos son baratos de generar con verdad exacta, así que el
objetivo es alcanzable aquí; primero se corre una muestra estratificada de 10.000 para ajustar (sólo con la parte
de entrenamiento) y después las 50.000 completas, con cifras por dimensión y separadas en entrenamiento y reserva.

## Batería controlada propia (pedida por Xavi el 18-12-2026)

Casos sintéticos con verdad exacta, generados de forma reproducible (semilla fija): se conoce la fuente y su variante,
la posición de cada glifo (colocación con HarfBuzz/rustybuzz), el kerning, el tracking, la línea base, el grosor y el
fondo limpio sin texto. Fuentes solo con licencia libre (OFL/Apache, p. ej. Google Fonts). Fondos: liso, degradado,
textura y foto; después, versiones degradadas (ruido, JPG, giro, escaneo simulado). Va junto a los benchmarks
públicos, no en su lugar.

| Propiedad | Métrica | Umbral para aprobar |
|---|---|---|
| Identidad de la fuente | familia y variante (peso, estilo, ancho, eje wght) exactas | 100 % cuando la fuente está incrustada o instalada; si no, se nombra y se da la libre más parecida con su % |
| Fidelidad de glifos | IoU de la máscara de cada glifo a 4× y distancia de Hausdorff del contorno | IoU ≥ 0,99 y Hausdorff ≤ 0,5 px |
| Kerning | error del avance de cada par de letras vecinas | ≤ 0,25 px (y ≤ 1/100 de em) |
| Línea base | desviación vertical de la línea base | ≤ 0,25 px |
| Grosor | grosor del trazo (mediana de la transformada de distancia) frente a la referencia | dentro de ±2 % |
| Tracking | espaciado global: error medio por carácter y ancho total de la línea | ≤ 0,1 px por carácter y ±0,2 % del ancho |
| Sustitución de texto | píxeles que cambian fuera de la caja del texto editado | 0 |
| Reconstrucción del fondo | frente al fondo limpio conocido: PSNR, ΔE2000 percentil 99, OCR de restos | PSNR ≥ 40 dB, ΔE p99 ≤ 2, 0 restos legibles |
| Integridad del SVG | las 6 comprobaciones del evaluador estructural | 100 % |
| Fidelidad del rasterizado | SVG rasterizado (Chrome y resvg) frente a la referencia: nota de la app y diferencia máxima | nota ≥ 99,9 % |

Criterio global: «2025» → «2026» debe dar un resultado indistinguible de una imagen hecha con «2026» desde el origen
(las diez propiedades aprobadas a la vez) y el texto debe seguir siendo editable.
Las cifras se dan por propiedad, en entrenamiento y reserva por separado, y forman parte de las 50.000 pruebas.
