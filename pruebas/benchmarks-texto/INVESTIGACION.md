# Benchmarks para subir Recrear de ~135 a 190 (investigación del 19-12-2026)

Pedida por Xavi el 19-12-2026: qué benchmarks permitirían pasar de 135 a 190–200 en la escala acordada, por qué cada
uno es mejor que sus alternativas y qué aportaría. Licencias, tamaños y enlaces comprobados en sus fichas ese día; lo no
comprobado va marcado. Los puntos son estimaciones razonadas, no medidas, y se solapan (no se suman sin más).

## Resumen

- Los que más pueden mover la cifra y además tienen licencia libre:
  - **OTR**: borrado de texto con el fondo limpio exacto, CC BY 4.0.
  - **TextEdit**: 2.148 ediciones de texto con la verdad editada a mano, MIT.
  - **WhatFontIs-Bench**: fuente exacta en condiciones de foto, CC BY 4.0.
- Español administrativo: no existe un benchmark adecuado; hay que construirlo con el **BOE**, que permite reutilizar sus
  PDF también con fines comerciales. Se comprobó que llevan **Arimo incrustada** (ya está en el catálogo): da la verdad
  exacta del texto, la fuente y la posición de cada glifo.
- Geometría fina (interletraje, línea base, grosor): no hay ningún benchmark público con verdad por glifo; hay que
  ampliar la batería sintética (punto 2).
- Hasta dónde se llega, con honestidad:
  - solo con estos benchmarks y afinando el motor actual: **135 → ~155–165**;
  - **~170–185** exige técnica nueva: relleno del fondo con un modelo ONNX, PP-OCRv6, clases de equivalencia para las
    fuentes clon y un modelo del rasterizado;
  - para 190+ hay que redefinir metas físicamente imposibles (PSNR ≥ 40 dB detrás de letras sobre una foto) y decirlo
    abiertamente; 200 no es alcanzable.

## Cómo se estiman los puntos

Quedan 65 puntos (de 135 a 200), repartidos según lo lejos que está cada área del 96 %: fuente exacta 12, geometría 14,
edición y fondo 17, lectura y localización 15, vectorización 4, color y otros 3. El aporte de cada benchmark es la parte
de ese hueco que permite cerrar afinando el motor actual, sin técnica nueva.

## Recomendados, por orden de impacto

### 1. OTR (Overlay Text Removal)
- https://huggingface.co/datasets/cyberagent/OTR · arXiv 2510.02787 (ACM Multimedia 2025).
- Licencia CC BY 4.0 → sirve para entrenar y afinar. Las fotos de base son de MS-COCO y Open Images V7: no subirlas al
  repositorio; subir scripts e ids.
- Parquet. Reserva oficial: OTR-easy 5.538 casos (≈5,6 GB, fondos simples) y OTR-hard 9.055 (≈7,5 GB, texto sobre
  objetos). Entrenamiento: 74.716 casos (≈74 GB). Cada caso trae la imagen con texto, la imagen limpia exacta, las
  palabras y sus cajas; el texto está dibujado con unas 200 fuentes de Google Fonts.
- Mide borrado de texto y reconstrucción del fondo (PSNR, SSIM, AGE, pEPs).
- Por qué este: es el único conjunto grande con fondo limpio exacto (el texto se añadió por programa). SCUT-EnsText es no
  comercial, pide formulario firmado y su verdad retocada difiere del original 42,7 dB de media fuera del texto (lo mide
  el propio artículo de OTR); Flickr-ST es no comercial con formulario; GDB solo trae 100 casos de borrado.
- Aporta: PSNR ≥ 40 dB (28/19 %), sin restos (87/66 %), 0 px fuera de la caja (81/76 %) y localización de líneas sobre
  fotos (texto exacto 85/80 %). Referencia publicada: OTR-hard 31,8 dB (detector + SAM + LaMa), OTR-easy 52,3 dB: 40 dB
  es realista en fondos sencillos, no sobre objetos complejos.
- Puntos: +3 a +5 con el motor actual (máscara por carácter, halo de antialias y JPEG, relleno según el tipo de fondo);
  hasta +8 con un relleno ONNX.
- Uso: afinar con 5–10 mil casos estratificados del entrenamiento; reserva: OTR-easy y OTR-hard completos; medir PSNR
  dentro de la caja y en la imagen entera, y OCR sobre la zona borrada para detectar restos.
- Riesgos: inglés; texto superpuesto, no impreso ni escaneado; 80 GB (bajar solo la reserva y parte del entrenamiento).

### 2. Batería sintética ampliada con verdad por glifo (a construir)
- No existe ningún benchmark público de geometría con verdad por glifo (GDB solo pide el interletraje en em desde la
  maqueta; FontAtlas no trae cajas por letra). «Learning to Kern» (arXiv 2402.14313) usa la misma receta con 2.558
  Google Fonts.
- Todo sirve para entrenar: fuentes OFL/Apache/UFL (google/fonts, @fontsource), textos del BOE (con cita) o propios,
  fondos limpios de OTR y páginas del BOE, degradación con Augraphy (MIT, https://github.com/sparkfish/augraphy).
- Qué meter, apuntando a lo que hoy falla:
  1. eje de grosor continuo de las fuentes variables (pasos de 10): verdad exacta del grosor y de los grosores vecinos;
  2. varias versiones de cada familia (estática y variable, commit fijado de google/fonts): cubre el fallo de versión
     visto en FontAtlas (Yanone Kaffeesatz, Cormorant Garamond);
  3. tres o cuatro modelos de rasterizado (gamma, hinting, oscurecimiento, subpíxel): el ±2 % de grosor depende tanto
     del rasterizador como de la fuente;
  4. pares de fuentes clon en condiciones idénticas (Carlito/Lato, Heebo/Roboto, Arimo/Liberation Sans);
  5. español con tildes, ñ, ¿ ¡ y vocabulario administrativo;
  6. fondos liso, degradado, textura, foto y documento;
  7. verdad completa: posición subpíxel de cada glifo, avance, kerning, línea base, cuerpo, máscara alfa y fondo limpio.
- Aporta: Hausdorff (80/76), grosor (69/73), espaciado (76/77), interletraje (88,7/88,1), línea base (87,9/87,3) y los
  fallos por grosores vecinos. Puntos: +3 a +5.
- Uso: 10.000 casos para afinar y 10.000 de reserva con semilla fija, separados por familia × fondo.
- Riesgo: sobreajustar al rasterizador propio; validar siempre con datos reales (puntos 3, 5, 7 y 11).

### 3. BOE-ES: documentos administrativos españoles con verdad exacta (a construir con datos abiertos)
- API: https://www.boe.es/datosabiertos/api/boe/sumario/AAAAMMDD (probada) · condiciones:
  https://www.boe.es/informacion/aviso_legal/index.php
- Reutilización permitida «para fines comerciales y no comerciales» → sirve para entrenar y publicar, citando «Fuente de
  los datos: Agencia Estatal Boletín Oficial del Estado» (o «Basado en datos de…» si se modifica), sin desnaturalizar el
  sentido, con la fecha de actualización y las modificaciones señaladas, sin aparentar carácter oficial, cumpliendo RGPD
  y LOPDGDD; escudos y logotipos quedan fuera.
- Comprobado: el PDF BOE-A-2026-26480 (18-12-2026) tiene capa de texto exacta y Arimo Regular, Bold e Italic incrustadas.
- Mide lectura y localización de líneas en documentos administrativos españoles (tablas, anexos, modelos de solicitud),
  fuente y cuerpo, posición real de cada glifo (del PDF) y robustez en tres pistas: limpio, degradado digital e
  impreso/fotografiado.
- Por qué este: XFUND-es son 199 formularios y no comercial; MultiFinBen-es es de Perú y no trae cajas; PureDocBench,
  OmniDocBench y Real5 están en inglés y chino.
- Aporta: el equivalente español de PureDocBench (87,5 / 78,3 / 66,5) y del texto exacto, con geometría medida en
  documentos reales: el caso de uso real de la app. Puntos: +3 a +4.
- Uso: ~1.000 páginas de las secciones I y III a 150, 200 y 300 ppp; pista digital con Augraphy; pista real con 200–300
  páginas impresas y fotografiadas (ahí se mide el texto, no las cajas); reserva por fecha (p. ej. días pares).
- Riesgos: la sección II (nombramientos) lleva nombres de personas: evitarla o anonimizar; poca variedad tipográfica.

### 4. TextEdit (OpenCompass, del artículo InternVL-U)
- https://huggingface.co/datasets/opencompass/TextEdit · arXiv 2603.09877 (marzo de 2026).
- Licencia MIT → sirve para entrenar; el origen de las fotos no está declarado: no redistribuir las imágenes.
- 0,57 GB: 2.148 pares (original + imagen editada a mano como verdad, texto de origen y de destino); 1.387 reales
  (carteles, ropa, oficinas, prensa) y 761 virtuales (ilustraciones, portadas, infografías, capturas); todo en escritura
  latina, con ediciones como «2014 → 2015».
- Por qué este: el único con verdad editada a mano y licencia permisiva (VDE y ScenePair no tienen licencia; ScenePair son
  pares «del mismo estilo»; TextEditBench no declara licencia; TextSculpt-Bench usa un juez GPT).
- Aporta: texto correcto tras editar (VDE 75/74), 0 px fuera de la caja (81/76) y parecido con la verdad dentro de la
  caja (SSIM, ΔE). Puntos: +2 a +3.
- Uso: afinar con la mitad (por categoría y hash del id) y reservar la otra; el miniset oficial de 500 como control
  rápido; VDE pasa a ser solo reserva. Riesgo: la verdad es manual y no única (no exigir 0 px dentro de la caja).

### 5. WhatFontIs-Bench v1 y v2
- https://huggingface.co/datasets/whatfontis/WhatFontIs-Bench · https://github.com/whatfontis/WhatFontIs-Bench ·
  preprint en Zenodo (doi:10.5281/zenodo.22876579, 21-9-2026).
- CC BY 4.0 → sirve para entrenar (fondos CC0, palabras de COCO-Text v2; las fuentes no van incluidas).
- v1: 11.995 imágenes con 600 fuentes (≈2 GB). v2: 60.000 imágenes con 3.000 fuentes (≈8,2 GB). Cada imagen trae la
  fuente exacta con su peso, cajas de palabra y de cada letra y los parámetros de render; tres niveles de dificultad
  (desenfoque, JPEG 65–95, luz desigual, sombras); subconjunto rápido «quick1200».
- Cobertura calculada: 109 de las 215 familias de la app están en v2 (2.180 imágenes) y 70 en v1.
- Por qué este: el único reciente con licencia libre y etiqueta exacta en condiciones de foto (AdobeVFR: no comercial,
  formulario y fuentes de Adobe; GoogleFontsBench: sin licencia, 59 GB, 32 familias; FontBench: 50 familias; FRB: 15).
- Aporta: fuente exacta con degradación real (batería 87,9/87,7), parte del fallo en GDB (59/61) y, con las 2.891
  fuentes que no están en el catálogo, medir la respuesta «no está; la libre más parecida es…». Puntos: +2 a +3.
- Uso: afinar solo dentro de v2 separando por fondo y dificultad; no entrenar con v1 y medir con v2 (comparten 513
  fuentes). Riesgo: lo publica el vendedor de un servicio de identificación; texto sintético sobre fotos reales.

### 6. HierText (Google)
- https://github.com/google-research-datasets/hiertext · CVPR 2022 (arXiv 2203.15143). CC BY-SA 4.0 → entrenar (lo
  derivado que se distribuya, con la misma licencia).
- 11.639 imágenes de Open Images (8.281 / 1.724 / 1.634), ~1,2 M de palabras con jerarquía palabra → línea → párrafo;
  verdad del test pública desde el 2-12-2024; evaluador de líneas.
- Por qué este: TextOCR y COCO-Text solo anotan palabras; Total-Text e ICDAR/MLT son no comerciales o con registro, y
  MLT no incluye español.
- Aporta: líneas en fondos difíciles (texto exacto 85/80; línea hallada en VDE 96/91). Puntos: +1,5 a +2,5.
- Riesgos: inglés y escenas, no documentos; repositorio archivado desde abril de 2026.

### 7. Crello v5.1 (CyberAgent) — pendiente de decisión
- https://huggingface.co/datasets/cyberagent/crello. CDLA-Permissive-2.0, pero la ficha obliga a aceptar los acuerdos de
  VistaCreate, que prohíben extraer elementos de los diseños → solo medir y no subir, si Xavi lo acepta.
- 19.479 / 1.852 / 1.971 diseños con capas ya rasterizadas; 260 familias (73 en el catálogo); por carácter negrita,
  cursiva, color y línea; por texto interlineado, interletraje y giro. Componiendo las capas sin el texto se obtiene el
  fondo exacto de un diseño real.
- Aporta: familia en diseños (GDB 59/61), espaciado e interlineado (76/77), color ΔE (69/78) y borrado sobre fondos de
  diseño. Puntos: +1,5 a +3.

### 8. Real5-OmniDocBench
- https://huggingface.co/datasets/PaddlePaddle/Real5-OmniDocBench · arXiv 2603.04205. Apache-2.0 en la ficha, pero las
  páginas vienen de OmniDocBench v1.5 («solo investigación, no comercial») → solo medir.
- 6.775 imágenes: las mismas 1.355 páginas en 5 condiciones físicas reales (escaneo, pliegue/arrugado/enrollado, foto de
  pantalla, iluminación, inclinación), 1:1 con su original.
- Aporta: diagnóstico por condición de PureDocBench real (66,5) y digital (78,3). Puntos: +1,5 a +2,5. Medir texto, no
  cajas; basta un subconjunto de 200 páginas × 5 condiciones.

### 9. DocLayNet v1.2 (IBM)
- https://huggingface.co/datasets/docling-project/DocLayNet-v1.2 · KDD 2022. CDLA-Permissive-1.0 → entrenar (confirmar).
- 80.863 páginas reales (finanzas, artículos, leyes y reglamentos, licitaciones públicas, manuales, patentes) con el PDF
  original y celdas de texto exacto por línea con caja y nombre de fuente (el tamaño vale siempre 1,0: el cuerpo hay que
  sacarlo del PDF).
- Aporta: líneas y texto en documentos reales, robustez del lector de PDF y medir «la fuente libre más parecida» cuando
  la original es comercial. Puntos: +1,5 a +2,5. Riesgo: casi todo en inglés; rasterizar de nuevo el PDF.

### 10. Clker-SVG
- https://huggingface.co/datasets/nyuuzyou/clker-svg (2025). CC0 → sin restricciones. 255.758 SVG de clipart (2,6 GB).
- Por qué este: SVG originales a gran escala y totalmente libres (SVG-Bench no declara licencia; MMSVG-2M es NC-SA con
  acceso condicionado).
- Aporta: vectorización (se rasteriza, se recrea y se compara: % de píxeles de las formas solas, tamaño del SVG frente al
  original y piezas frente a trazados originales). Puntos: +1 a +2.

### 11. LICA (muestra pública)
- https://huggingface.co/datasets/lica-world/lica-dataset · arXiv 2603.16098. CC BY 4.0 → entrenar.
- 1.148 diseños con JSON por componente (familia con peso, cuerpo, interlineado, interletraje, color, giro) y PNG; en una
  muestra, el 87,7 % de los textos usa familias que la app ya tiene.
- Aporta: cuerpo, interlineado, interletraje y color. Puntos: +1 a +1,5.
- Riesgo importante: GDB está construido sobre estos mismos 1.148 diseños: separar por template_id y dar las cifras de
  GDB solo con las plantillas no usadas.

### 12–17. Español y comparación (pequeños)
- **XFUND-es** (https://github.com/doc-analysis/XFUND, ACL 2022): CC BY-NC-SA 4.0 → solo medir; 199 formularios
  españoles reales escaneados. +0,5 a +1.
- **MultiFinBen SpanishOCR** (https://huggingface.co/datasets/TheFinAI/MultiFinBen-SpanishOCR, arXiv 2506.14028): MIT o
  Apache (se contradicen), pide aceptar condiciones; 11,7 GB de documentos regulatorios de Perú, sin cajas. +0,5 a +1.
- **CC-OCR**, pista Spanish_150 (https://huggingface.co/datasets/wulipc/CC-OCR, arXiv 2412.02210): sin licencia de datos
  explícita → solo medir; 150 imágenes con tildes y ñ. +0,5.
- **IDNet-2025**, España (https://huggingface.co/datasets/cactuslab/IDNet-2025, arXiv 2408.01690): CC BY 4.0; DNI
  sintéticos. +0,5. **Ética: no usar sus carpetas de fraude para afinar la sustitución de texto** (mejorarían la
  capacidad de falsificar documentos de identidad); se recomienda que la app detecte documentos de identidad y bloquee
  o marque visiblemente la edición.
- **SVG-Bench** (StarVector, CVPR 2025): sin licencia → solo medir; la referencia estándar imagen → SVG para compararse
  con Potrace, VTracer, AutoTrace, LIVE y DiffVG. +0,5.
- **DocPTBench** (https://huggingface.co/datasets/topdu/DocPTBench, arXiv 2511.18434): origen no claro → solo medir; si
  desdoblar la página ayuda. 0 a +0,5.
- Otros que suman poco: tech4humans/signature-detection (Apache-2.0, con aceptación; no leer firmas como texto) e
  hyperbots-inc/synthetic-stamped-documents (CC BY 4.0; sellos sobre el texto).
- Lo que ya hay y conviene exprimir: FontAtlas-100K completo (de 3.000 a 100.000), la tarea de borrado y las tareas SVG
  de GDB, y VDE solo como reserva.

## Lo que depende de técnica, no de benchmarks

| Hueco | Por qué un benchmark no lo arregla | Técnica (licencia comprobada) | Aporte |
|---|---|---|---|
| PSNR ≥ 40 dB sobre textura o foto | Lo que hay detrás de las letras no está en la imagen; lo mejor publicado: 31,8 dB en OTR-hard, 30,2 dB en GDB | Relleno analítico en fondos lisos y degradados; para textura y foto, MI-GAN (MIT, ONNX) o LaMa (Apache-2.0); máscaras por carácter (Nakada y Kubota 2025, arXiv 2511.22499) | +5 a +8 |
| Localización de líneas | Depende del detector | PP-OCRv6 (PaddleOCR 3.7.0, junio de 2026; ONNX Apache-2.0; según Paddle, su detector medium gana +4,6 de Hmean al de PP-OCRv5_server: medición suya) | +3 a +5 |
| Fuentes clon | Carlito deriva de Lato con métricas de Calibri; Heebo extiende el latín de Roboto: glifos casi iguales | Clases de equivalencia + desempate por avances; varias versiones de cada familia como candidatas | +2 a +4 |
| Grosor ±2 % y Hausdorff | Dependen del rasterizador | Estimar el modelo de rasterizado de cada imagen (gamma, hinting, oscurecimiento) | +2 a +4 |
| Vectorización de fotos (0,6–40 %) | Una foto no es vectorial | Medirla aparte (PSNR del dibujo vectorial solo) | 0 (cambio de métrica) |

Totales estimados: benchmarks con el motor actual afinado +20 a +30 → ~155–165; con la técnica de la tabla ~170–185.
Para 190–200 habría que medir el PSNR por clase de fondo (≥ 40 dB solo en liso y degradado; en textura y foto, ΔE p99,
LPIPS y «sin restos») y aceptar las clases de equivalencia de las fuentes clon: cambios de métrica que deben declararse,
no mejoras.

## Tabla resumen (por impacto)

| # | Benchmark | Área | Licencia → uso | Tamaño | Puntos | Fase |
|---|---|---|---|---|---|---|
| 1 | OTR | Fondo, sustitución, líneas | CC BY 4.0 → entrenar | 13 GB reserva (+74 GB entrenamiento) | +3/+5 | 1 |
| 2 | Batería ampliada (construir) | Geometría, grosor | OFL/Apache/MIT → entrenar | generada | +3/+5 | 2 |
| 3 | BOE-ES (construir) | Lectura en español, fuente, geometría | Reutilización BOE → entrenar | ~1 GB | +3/+4 | 2 |
| 4 | TextEdit | Edición | MIT → entrenar | 0,57 GB | +2/+3 | 1 |
| 5 | WhatFontIs-Bench | Fuente exacta | CC BY 4.0 → entrenar | 2 + 8,2 GB | +2/+3 | 1 |
| 6 | HierText | Líneas | CC BY-SA 4.0 → entrenar | 3,9 GB | +1,5/+2,5 | 3 |
| 7 | Crello v5.1 | Fuente, espaciado, color, fondo | CDLA-P-2.0 + VistaCreate → medir | 1,55 GB (test) | +1,5/+3 | decisión de Xavi |
| 8 | Real5-OmniDocBench | Robustez | origen no comercial → medir | 16,9 GB | +1,5/+2,5 | 3 |
| 9 | DocLayNet v1.2 | Líneas, PDF | CDLA-P-1.0 → entrenar | 5,4 GB (val + test) | +1,5/+2,5 | 3 |
| 10 | Clker-SVG | Vectorización | CC0 → entrenar | 2,6 GB | +1/+2 | 5 |
| 11 | LICA | Cuerpo, espaciado, color | CC BY 4.0 → entrenar (separar de GDB) | 1 GB | +1/+1,5 | 2 |
| 12 | XFUND-es | Formularios en español | NC-SA → medir | 0,35 GB | +0,5/+1 | 4 |
| 13 | MultiFinBen-es | Lectura en español | MIT/Apache, con aceptación | 11,7 GB | +0,5/+1 | 4 |
| 14 | CC-OCR-es | Lectura en español | → medir | 56 MB | +0,5 | 4 |
| 15 | IDNet-ESP | Lectura de DNI | CC BY 4.0 → medir (ver ética) | 8 GB | +0,5 | 4 |
| 16 | SVG-Bench | Vectorización | sin licencia → medir | <1 GB | +0,5 | 5 |
| 17 | DocPTBench | Robustez | → medir | 16,9 GB | 0/+0,5 | opcional |

## Plan por fases

- Fase 0 (sin descargas): FontAtlas completo; tarea de borrado y tareas SVG de GDB; definir el PSNR por clase de fondo y
  las clases de equivalencia de fuentes clon.
- Fase 1 (≈24 GB): OTR (reserva + ~10 % del entrenamiento), TextEdit y WhatFontIs v2; probar MI-GAN y LaMa en ONNX.
- Fase 2 (construir): batería ampliada y BOE-ES, más 200–300 fotos propias de páginas impresas; LICA separado por
  plantilla.
- Fase 3 (≈12 GB): HierText, DocLayNet (validación + test) y Real5 (200 páginas × 5); probar PP-OCRv6 como detector y
  como tercer lector.
- Fase 4 (español): XFUND-es, CC-OCR-es, MultiFinBen-es (aceptar condiciones) e IDNet-ESP (solo lectura).
- Fase 5 (vectorización): Clker-SVG y SVG-Bench «simple».
- Pendientes de decisión de Xavi: Crello (acuerdos de VistaCreate), MultiFinBen (aceptación) y OCRGenBench (formulario).

## Descartados (para no perder tiempo)

AdobeVFR (formulario, no comercial, fuentes de Adobe) · GoogleFontsBench / font_crops_v5 (sin licencia, 59 GB, 32
familias) · FontBench (etiquetas gruesas, 50 familias) · FRB (15 fuentes) · SCUT-EnsText (no comercial, formulario,
verdad con artefactos) · Flickr-ST (no comercial) · TextSeg (solo académico) · StyleText (imágenes FLUX, métrica CLIP) ·
TextSculpt-Bench (juez GPT, sin pares) · VTPBench (no comerciales + juez GPT-4o) · AnyText-benchmark (sin licencia de
datos, generación) · ScenePair (sin licencia, «mismo estilo») · MMSVG-Bench / MMSVG-2M (sin SVG de verdad, NC-SA) ·
Unlimited-SVG-Bench (sin licencia; no verificado a fondo) · Total-Text, ICDAR MLT (no comerciales; MLT sin español) ·
FUNSD (inglés, no comercial) · OmniDocBench original (solo investigación) · Wild-OmniDocBench (sin licencia) ·
olmOCR-bench (inglés, Markdown y fórmulas) · OCRBench v2 (preguntas y respuestas) · MIDV-2020 (124 GB, formulario) ·
TextOCR / COCO-Text (solo palabras) · CommonForms (campos de formulario) · UVDoc, DocUNet, DIR300 (desdoblado).

## Licencias y repositorio público

- Se puede subir con atribución: BOE-ES (menciones del BOE, sin datos personales), Clker (CC0), lo derivado de HierText
  (CC BY-SA), de DocLayNet (con su aviso) y de WhatFontIs y LICA (CC BY).
- OTR y TextEdit contienen fotos de terceros: subir solo scripts e ids.
- No subir nunca: Crello, XFUND, Real5, DocPTBench, CC-OCR, SVG-Bench, VDE, ScenePair, MultiFinBen ni IDNet.
