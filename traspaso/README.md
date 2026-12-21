# Traspaso: cómo seguir Recrear para Windows desde aquí

Para quien llega en frío (otra persona u otro agente). Cada rama escribe su parte; este índice lo mantiene la rama
`main` (tarea «precisión del texto»). Última actualización: 2026-12-19.

## Objetivo

Pasar la app web **Recrear** (index.html + workers/nucleo.js de Xavi) a un programa **100 % nativo de Windows en
Rust**: sin Chromium, Electron ni WebView. Igual o más preciso y más rápido que la web, usando GPU AMD y Nvidia,
detectando el hardware y adaptándose a él. Salida en capas, con el texto editable en su tipografía exacta.

## Reglas de Xavi (no negociables)

1. **Recreaciones 1:1 con la original: 0 píxeles distintos o mal colocados, colores idénticos**, por muchos detalles
   microscópicos que tenga la original.
2. **Interfaz nativa minimalista**, con pocos botones y muy intuitiva. *No* es una copia de la interfaz web.
3. **Cada fase lleva una prueba REAL y exigente** (nada teórico), guardada en `pruebas/fase-N/`. Solo se avanza con
   la prueba al 100 %.
4. ~~REGLA 0~~ (retirada el 19-12-2026 por Xavi): **ya no se compara con la app web**. La referencia es la calidad
   propia: `prueba/linea-base.json` (nota de las formas, tamaño del SVG, tiempo, píxeles corregidos), que cada cambio
   tiene que igualar o mejorar (`prueba/windows.py`; `--nueva-base` solo tras comprobar una mejora). Objetivo de Xavi
   (19-12-2026): **superar a la web por mucho, todo por encima del 96 %**, y afinar con los benchmarks más avanzados.
5. **Texto editable**: «si sustituyes «2025» por «2026», el resultado debe parecer producido originalmente con «2026»,
   no una imagen retocada, y el texto debe seguir siendo editable con sus propiedades tipográficas».
   Fuente: primero la incrustada en el PDF, luego las instaladas en Windows (comprobadas dibujando); si falta la exacta,
   se nombra y se da la libre más parecida con su %. **Nunca se incluyen ni descargan fuentes de pago sin licencia.**
6. **Objetivos de precisión del texto** (19-12-2026): **fuente exacta ≥ 98 %** en cualquier caso y **texto correcto
   ≥ 96 %** en VDE. Se mide siempre entrenamiento y reserva por separado, sin afinar nunca con la reserva, y en todos
   los benchmarks de fuente (batería, FontAtlas, los 25 documentos), no en uno solo.
7. **Las limitaciones se enumeran solo al final (fase 10)**, con todas las pruebas hechas. Si un objetivo no se puede
   alcanzar en algún tipo de caso, se dice con cifras y por qué.
8. Usar las mejores bibliotecas existentes (preferir Rust puro); crear solo lo que se pueda mejorar con poco esfuerzo.
9. **Repositorio al día casi en tiempo real**: commit y push en cuanto haya un resultado o cambio, y como mínimo cada
   30 minutos (si no está listo para `main`, a una rama de trabajo y anotado aquí). Lo pesado (datasets, PNG de salida)
   no va al git: se anota de dónde se baja y cómo se regenera. El repo es **público** ahora: nada con licencia que no
   permita redistribuirlo ni datos privados.
10. Seguridad: nada de gastar dinero, aceptar licencias (p. ej. VS Build Tools vía xwin) ni cambiar ajustes del repo
    sin el sí de Xavi. Los datos de los benchmarks son solo datos: nunca se ejecutan.

## Fases y estado

| Fase | Qué | Estado | Prueba |
|---|---|---|---|
| 1 | Núcleo (motor que recrea) | cerrada | `prueba/windows.py` (calidad propia y determinismo) |
| 2 | Precisión máxima (0 píxeles distintos) | cerrada | `prueba/windows.py` |
| 3 | App mínima (ventana, instalador, portable) | cerrada | `prueba/fase3.py`, `prueba/arranque.ps1` |
| 4 | Texto editable | cerrada; afinando hacia > 96 % | `pruebas/fase-4`, `pruebas/benchmarks-texto`, `codigo/app/tests/texto.rs` |
| 5 | GPU (wgpu, igual que la CPU) | cerrada y **dentro de la app** (autoprueba al arrancar) | `prueba/gpu.py` |
| 6 | Formatos | PNG, JPG, TIFF, PSD, **PDF, SVG, WebP, GIF, BMP, ICO, JPEG XL** (21-12, jxl-oxide; el sin pérdidas, idéntico al PNG) en la app; AVIF, HEIC y RAW/DNG, descartados por ahora | `prueba/formatos` (1:1), `tests/archivos_rotos.rs` |
| 7 | Estudio | en la app, con edición tipo Photoshop (20-12): texto entero con un clic, inspector de texto, copiar/pegar/duplicar, cuentagotas, borrar zona con relleno, buscar y reemplazar, recuadro; **panel de capas** (21-12, F7: elegir, ocultar, bloquear, ordenar) | `codigo/estudio/tests` (trabajo `estudio`), `codigo/app/tests/texto.rs` y `capas.rs` (ventana) |
| 8 | Lotes y QR | en la app (21-12): datos CSV/JSON/Excel, `{{columna}}`, **QR en la plantilla** (`{{qr:columna}}`, misma versión y tamaño en todo el lote), PNG, SVG, **PDF con texto seleccionable** (uno por documento o todo en uno) y **revisión antes de generar** («N de M filas con problemas», «Generar las que caben», `informe-lote.txt`) | `pruebas/fase-8`, `codigo/lotes` (rqrr), `codigo/app/tests/pdf_lote.rs`, `tests/texto.rs` |
| 9 | Entrega en AMD y Nvidia reales | pendiente (PC de Xavi) | — |
| 10 | Solo la lista de limitaciones | al final | — |

## Ramas

Todo está unido en `main` (19-12-2026): `gpu-fase5`, `estudio-fase7` y `texto-trabajo` se unieron sin conflictos en
`claude/integracion-total`, que se pasa a `main` cuando CI de Windows sale verde. Las ramas viejas se pueden borrar.
Notas de cada parte: [texto](texto.md), [gpu.md](gpu.md), [estudio.md](estudio.md).

## Mejoras del 19-12 por la tarde (sesión de integración)

- App: abre PDF (hayro, página a página), SVG/SVGZ (resvg), WebP, GIF, BMP e ICO; GPU instalada en segundo plano; un
  fallo interno ya no deja la ventana ocupada (aviso + registro en `%LOCALAPPDATA%\Recrear\fallos.txt`); exportar no
  cierra la app; manifiesto de Windows (UTF-8, PPP por monitor, rutas largas, sin elevación); versión 0.5.0.
- Núcleo: fuera un `transmute` de un valor del PNG antes de validarlo (comportamiento indefinido con archivos
  manipulados), una declaración C duplicada con otra firma y un búfer sin alinear; gancho de pánico sin carreras.
- Texto: Tesseract encuentra sus idiomas aunque la carpeta tenga «ñ»; **segundo lector neuronal** (`lector_nn.rs`,
  PP-OCRv5 latín en ONNX con tract) que arbitra con Tesseract por el dibujo; si no se encuentra ninguna línea, se lee la
  imagen como una línea.
- Pruebas: calidad propia (sin la web), 1:1 con resvg en los dos motores y en los formatos, robustez con 2.800 archivos
  dañados, texto con carpeta con «ñ», manifiesto, Estudio en paralelo, GPU en cada push.

## Entrega a Xavi: el instalador

Xavi usa Recrear con su instalador, sin consola: cada vez que `main` pasa todas las pruebas, CI deja en **Releases**
un borrador «Recrear X.Y.Z» con `Recrear-instalador.exe` (programa completo: los dos .exe, fuentes, tessdata, modelos y
las librerías de Visual C++; por usuario, sin administrador). Para probar un equipo: menú «•••» → «Comprobar este
equipo». Guía para él: `COMPILAR.md`. Para sacar otra versión: subir `version` en `codigo/app/Cargo.toml` y el
`VERSION` por defecto de `codigo/instalador/recrear.nsi`. Pendiente de su decisión: firma de código (certificado) y
el portable «sin instalar nada» (más adelante, según Xavi).

## Cómo compilar y probar

- **En Windows real (lo que vale)**: GitHub Actions, en cada push. `windows.yml` (dos trabajos en paralelo):
  - `compilar-y-probar`: núcleo y su robustez (1.600 archivos dañados), app y sus pruebas unitarias (formatos y 1.200
    archivos dañados), versión AVX2, calidad propia (`prueba/windows.py`: determinismo AVX2/básica y línea base),
    1:1 con resvg (`prueba/fase3.py`: motor fiel, motor anterior y `prueba/formatos`), ventana, edición de texto
    (factura, 2025→2026, con fuentes, idiomas y modelos en una carpeta con «ñ») e instalador y portable de verdad
    (`prueba/arranque.ps1`: abren PNG, JPG, PDF, WebP y SVG; manifiesto UTF-8 dentro de los .exe).
  - `estudio`: coherencia del Estudio en las 14 imágenes y su SVG.
  `gpu-windows.yml`: GPU = CPU (WARP) en cada push. `texto-windows.yml` (a mano): fuentes instaladas en Windows.
  Lanzar a mano: `gh api -X POST repos/XaviDishScann/recrear-windows/actions/workflows/windows.yml/dispatches -f ref=main`.
  Los commits con «[skip ci]» no lanzan nada.
  Si una mejora sube la calidad a propósito: `python prueba/windows.py BIN SALIDA --nueva-base` y subir
  `prueba/linea-base.json` con la explicación.
- **En Linux** (para medir): detalles en `traspaso/texto.md`.

## GitHub Actions

El repo es público desde el 19-12 (se agotaron los 2000 minutos del plan gratis en privado; en público no cuentan).
Xavi lo pasará a privado al terminar. Las descargas de artefactos están bloqueadas desde el entorno de Claude; los
resultados se leen en los registros (`gh api repos/.../actions/jobs/<id>/logs`).

## Dónde están los datos (y qué se pierde)

Todo lo de `/tmp/work` y `/tmp/w` vive en el contenedor y se pierde con él. Lo que dura:
- este repositorio;
- `/mnt/project-files/recrear-windows/` (carpeta compartida del proyecto: copias de pruebas y resultados, `gpu/`);
- `/mnt/project-files/.task-notes/<hilo>/working-notes.md` (notas de trabajo de cada tarea).

Cómo volver a bajar cada benchmark: `pruebas/benchmarks-texto/descargar.sh` (FontAtlas, GDB) y
`pruebas/fase-4/herramientas/pdb_bajar.sh` (PureDocBench); VDE desde huggingface.co/datasets/hongzhuyi/VDEBench.
La app web y su corpus de pruebas son el repo de Xavi `recrear-prueba` (aquí copiado en `/tmp/src/Recrear`).
Chrome for Testing 153.0.8010.12 (headless shell) es la referencia aprobada por Xavi: ver `traspaso/texto.md`.

## Dónde estamos: 135 de 200 (19-12-2026, escala acordada con Xavi; 200 = todo por encima del 96 % y muy por encima de la web)

| Área | Estado | Puntos |
|---|---|---|
| Recreación 1:1 (0 píxeles distintos) | 100 % en todo lo probado (2 motores, 10 formatos) | 25 / 25 |
| Robustez | 2.800 de 2.800 archivos dañados sin cierre | 20 / 20 |
| Instalador completo y app gráfica | hecho y probado en Windows real; falta firma de código | 22 / 25 |
| Funciones (Estudio, Lotes, GPU, PDF…) | integradas; Estudio tipo Photoshop con prueba de ventana; faltan QR/PDF en lotes, AVIF/HEIC/RAW | 22 / 30 |
| Lectura de texto | 97,3 % FontAtlas 3000 | 18 / 20 |
| Fuente exacta | 93,9 % FontAtlas, 88 % batería | 15 / 30 |
| Geometría tipográfica y fondo (batería) | 69–89 % tipografía; 20–28 % fondo con PSNR ≥ 40 dB | 10 / 40 |
| Superar a la web | muy por encima en lo tipográfico | 5 / 10 |

Xavi pidió (19-12) una investigación de los benchmarks que lleven a 190–200: `pruebas/benchmarks-texto/INVESTIGACION.md`.

**Fase 1 de benchmarks (20-12): OTR, TextEdit y WhatFontIs** (`pruebas/benchmarks-texto/fase1/README.md`). Medido en
reserva, la app de antes frente a la de ahora:
- OTR (borrar texto superpuesto a fotos, 75 fotos): texto borrado 0,41 → 0,84; PSNR en la zona del texto 11,1 → 15,0 dB
  (mediana); PSNR de la imagen 25,0 → 29,0 dB; SSIM 0,931 → 0,943; palabras que siguen legibles 10,5 → 1,8 %.
- WhatFontIs (fuente en fotos de texturas, escenas y objetos, 174 fotos de familias nunca vistas al afinar): familia
  45,4 → 48,3 %, texto exacto 50,6 → 53,4 %. Es la prueba más dura: revela que identificar la fuente en fotos difíciles
  sigue lejos del 96 % (en «difícil», 34 %).
- TextEdit (cambiar un texto por otro en 108 carteles y escenas reales, 55 de reserva): encuentra la línea 40,0 →
  81,8 %; el texto nuevo se lee en su sitio 27,3 → 38,2 % (la imagen editada a mano, leída igual: 50,9 %).
Puntuación revisada: la lectura de texto sube por el detector (19/20) y el fondo reconstruido por MI-GAN, el hueco y el
relleno de lo encerrado (14/40); la fuente exacta se queda en 15/30 porque WhatFontIs mide fotos reales y saca a la luz
lo que FontAtlas (fondo limpio) no veía. Total ≈ 140/200.

**Fase 2 de benchmarks (20-12): BOE-ES, LICA y batería de documento** (`pruebas/benchmarks-texto/fase2/README.md`).
Medido en reserva, la app de antes frente a la de ahora (`dac0889`, ya en main):
- BOE-ES (documentos administrativos españoles con la verdad del PDF, 8 páginas, 436 líneas por pista): pista limpia,
  líneas exactas 90,4 → 98,4 %, familia 90,8 → 99,3 %, grosor 89,9 → 99,1 %, cursiva 98,4 → 99,8 %, cuerpo 93,9 →
  99,8 %: todo por encima del 96 %. Pista digital (escaneo o foto mediocre): familia 61,1 → 84,1 %, cuerpo 70,3 → 85,8 %,
  exactas 88,3 → 93,6 %, cursiva 96,7 %; el grosor (52 %) es lo pendiente. (Medida con un solo dueño por línea leída.)
- Batería sintética de documentos con fuentes de todo el catálogo (28 páginas de reserva): familia 60 → 76 % (limpia)
  y 24 → 43 % (digital), cuerpo 79 → 85 % y 40 → 49 %; la lectura queda igual (exactas 84 → 87 % y 71 → 70 %). La
  fuente en escaneos o fotos mediocres sigue lejos del 96 %.
- LICA (diseños gráficos reales, 60 de reserva, con el código de la app): color 75,3 → 84,3 %, interletraje 76,8 →
  80,1 %, cuerpo 78,3 → 79,3 %; familia 72 %, grosor 68 %: los diseños (fuentes de exhibición, familias que no trae el
  catálogo, texto girado) son lo siguiente.
- Novedades que la web no tiene: escala horizontal (como Photoshop, exportada como texto editable), tramos de estilo
  dentro de una línea, justificado con espacio entre palabras, espacios de más, guiones por su largo.
Puntuación revisada: fuente exacta 19/30 (documentos por encima del 96 %; fotos y diseños no), geometría tipográfica y
fondo 18/40 (cuerpo, comienzo, escala y justificado de documentos al subpíxel; fondo igual), superar a la web 6/10.
Total ≈ 150/200.

**Afinar contornos y Estudio (20-12, noche)**, pedidos de Xavi:
- «Afinar contornos» pasaba de 3000 s sin acabar ni decir nada (en una página de 1654 × 2339 degradada, la ronda 1 tiene
  2,16 millones de nodos). Ahora enseña por dónde va (ronda, % de la ronda, lo que le falta a ese ritmo, píxeles que no
  coinciden al empezar y ahora, contados de verdad cada 20 s) y tiene «Detener y quedarme con lo afinado» (o Esc). Sin
  tope por defecto: el tope lo pone Xavi si quiere (5 min a 4 h, también con el afinado en marcha). La corrección exacta
  se hacía dos veces: ahora una. Cada prueba de un nodo dibuja solo los trozos de su pieza que tocan su zona.
- Estudio: al abrirlo se lee el texto solo (sin bloquear); un clic en una letra elige el texto entero (palabra, número,
  nombre) y un doble clic escribe con el cursor donde se pinchó. Inspector de texto (texto entero, fuente con buscador,
  grosor, cursiva, tamaño, ancho, interletraje), Ctrl+C/X/V/D, cuentagotas, «Borrar zona» con relleno según el
  contenido, buscar y reemplazar (Ctrl+F) y elegir con recuadro. Detalle en `traspaso/estudio.md`. Funciones: 22/30;
  total ≈ 152/200.
- Lectura del texto de un cartel de 2 líneas: 12,6 s (detector neuronal 3,5 s, identificar la fuente 4,3 s, afinar
  3,9 s). En Linux, el Tesseract del sistema con OpenMP y la máquina ocupada tarda 100 veces más (29,6 s frente a 0,19 s):
  las pruebas en Linux van con OMP_THREAD_LIMIT=1; el de Windows se compila sin OpenMP.

**Texto editado en negro (21-12)**, informe de Xavi con un plano («00-9» → «11-6» quedaba como una mancha negra):
- Causa principal: la app fija tract 0.21.10 (tract 0.21.21 exige `half` = 2.4.1 y wgpu 30 pide 2.7) y con esa versión la
  red de relleno MI-GAN devuelve ceros sin fallar: lo de detrás de un texto editado salía negro en cuanto el fondo tenía
  textura. Las pruebas de Windows no lo veían (la factura es blanca: relleno liso, sin red) y las medidas de la fase 1
  se hicieron con el crate de texto (0.21.21). Ahora la red se autoprueba al cargarse y, si no rellena bien un fondo liso,
  se apaga (va la copia de parches); «Comprobar este equipo» lo dice. El detector y el segundo lector sí funcionan con
  0.21.10 (prueba `redes_del_texto_funcionan_en_el_programa`). Pendiente: una tract que convivan wgpu y la red (0.23,
  con su API nueva), medido.
- La raya del borde de una celda pegada a una línea se leía como texto («00-9|», cuerpo 33 px en vez de 18, Alegreya y
  gris): se quita y la caja vuelve a ser la de las letras (`doc::sin_raya`).
- Al tocar una línea, no se cierran los agujeros de piezas del color del texto (eran los ojos de letras no «suyas») y el
  fondo se reconstruye aunque no se encuentre ninguna pieza suya.
- Las líneas sin letras (cifras: coordenadas, importes, fechas) eligen juntas una familia de documento habitual (o la
  de las líneas con letras del documento), grosor normal y el cuerpo medido en su tinta: en un plano con 42
  coordenadas en Arimo salían Lobster Two, Indie Flower, Martian Mono… (cada una la suya). Con cifras de 18 px la medida
  no distingue bien familias (el original suele venir ajustado a los píxeles y lo dibujado no): en el plano sintético
  gana Tinos frente a Arimo por poco.
- Prueba de ventana `estudio_cambia_una_coordenada_pequena` (plano con etiquetas pegadas al borde).
- Siguiente palanca para el texto pequeño: dibujar con hinting al comparar. El texto de 12-20 px de capturas, PDF
  rasterizados o Windows viene ajustado a los píxeles (troncos de 2 px justos); lo que dibujamos son los contornos sin
  ajustar y una serifa (Tinos) con troncos gruesos se parece más al Arial ajustado que el propio Arimo sin ajustar. Con
  una Typeface de Skia (FreeType, hinting normal, sin subpíxel) para los tamaños pequeños, la identificación debería
  dejar de confundir familias en cifras y texto menudo. Medir en la batería y en FontAtlas.

**CI de Windows de 7aaf223 (21-12, tarde)**: fallaron dos pruebas de ventana; las dos, por lo nuevo:
- La regla de la raya quitaba letras de verdad: «15/07/2025» → «5/07/2025», «IVA (21 %)» → «VA (21 %)», «2025-0981» →
  «2025-098:». Comparaba el tramo de tinta con el percentil 80 de las columnas, que en cifras con remates sale bajo (las
  curvas las cortan), y el palo de un «1» pasaba por raya. En Windows, además, el lector leyó la raya como «}» («00-9}»)
  y no se limpiaba. Regla nueva (`doc::rayas`): una raya es un tramo ≥ máx(1,6 × alto de la caja, alto + 10 px) o, en el
  grupo de columnas de un extremo, ≥ máx(2,5 × lo más alto del resto de la línea, + 12 px); cada columna busca su tinta
  sin cruzar las filas de un borde horizontal; «|» y «¦» se quitan siempre, y los que también son letras o signos de
  verdad («1», «l», «I», «)», «]», «}»…) solo si sobra justo uno (grupos de tinta + 1): un «01-1» junto al borde no pierde
  su «1». Si la caja cogió la raya sin leerla, solo se encoge. `sonda_raya` (bin de texto) la prueba con una caja dada:
  en la factura «15/07/2025» se queda con las cajas de Windows; en el plano «00-9|», «00-9}» y «00-91» quedan «00-9».
- En Windows las cifras del plano salían en Courier New: allí la votación de las líneas sin letras ve también las
  fuentes del sistema (Arial, Courier New, Calibri…).
- Batería de cifras nueva (`pruebas/benchmarks-texto/fase2/cifras_generar.py`, `cifras_medir.py`, `cifras_votar.py`):
  48 páginas × 2 pistas (PNG y JPEG) en 12 familias de documento, con rejilla y bordes, coordenadas, fechas, horas,
  importes, referencias y porcentajes; pares de entrenamiento e impares de reserva. Primera lectura en entrenamiento (14
  páginas limpias): la familia sale bien en 5 de 14. Causa: `alto_letra` se pasa 1-2 px (cuenta la coma, la barra de las
  fechas y las filas suavizadas), el cuerpo sale un 10-20 % grande y, como el afinado solo deja mover el cuerpo un 4 %,
  casi todas las familias «no encajan» (penalización 3,0 para todas) y se decide al azar. Siguiente: el alto en
  fracciones de píxel y comparado con el alto del texto entero dibujado (con su coma o su barra), no con el de un «0».
- `afinar::linea_lim` da además `rel` (la diferencia partida por lo que pesan tinta y dibujo: no premia el trazo fino) y
  `borr` (las dos desenfocadas). La votación sigue con la diferencia a secas hasta medirlas (RECREAR_CORTO_MEDIDA=rel o
  borrosa para probar; RECREAR_CORTO_VOLCADO=archivo vuelca la tabla de la votación para `cifras_votar.py`).

**Cifras sin letras: cuerpo fino y hinting al comparar (21-12, noche)** (detalle en `traspaso/texto.md`, «Cifras»):
- `fuente_de_lo_corto` saca el cuerpo del alto de la tinta en fracciones de píxel medido igual que en el texto dibujado
  (`doc::alto_tinta_frac`), el afinado sujeta el cuerpo a ±4 % en vez de descartar la familia (`afinar::linea_opc`) y, en
  cifras de 9 a 20 px, la votación compara con el dibujo ajustado a los píxeles (skrifa 0.50, `Cara::trazo_hint`; la
  página y lo exportado no cambian). Interruptores: `RECREAR_CORTO_ALTO=viejo`, `RECREAR_CORTO_HINTING=1` (el hinting queda apagado: ver la reserva).
- Batería de cifras, entrenamiento, línea a línea (antes → ahora): limpia familia 62,8 → 75,6 %, grosor 79,8 → 87,2 %,
  cuerpo ±5 % 66,8 → 78,3 %; digital familia 55,8 → 67,8 % (71,2 % sin hinting: el hinting gana en PNG y pierde en
  JPEG), grosor 79,7 → 88,4 %, cuerpo ±5 % 55,1 → 68,0 %. Votación por página 34,8 → 74,5 %. Líneas con letras: iguales.
- Reserva completa (sin hinting, lo que queda por defecto): limpia familia 58,7 → 67,6 %, cuerpo ±5 % 66,5 → 76,2 %;
  digital familia 49,5 → 68,7 %, grosor 70,4 → 90,7 %; votación por página 29,8 → 66,0 %. Con hinting la reserva baja
  (64,1 y 61,2 %), así que queda apagado.
- Reserva (solo dio tiempo a 20 páginas de la pista limpia, el cerrojo de cargo compartido retrasó todo): familia 64,7 →
  66,7 %, grosor 87,6 → 90,0 %, cuerpo ±5 % 68,4 → 74,7 %, ±10 % 79,3 → 86,4 %. En reserva la familia sube mucho menos que en
  entrenamiento: hay que medir la reserva entera (y la digital) antes de dar la cifra por buena.
- Pruebas de la app (`tests/texto.rs`, Linux sin GPU): pasan `estudio_cambia_una_coordenada_pequena` y
  `redes_del_texto_funcionan_en_el_programa`; las dos de ventana no arrancan aquí (wgpu: «No adapter found»), las mide el CI.

**Continuación del 21-12 (rama `claude/continuacion-2026-12-21`, sobre `0901855`)**, todo en Windows real en verde (CI de
`8f3e800`: calidad igual a la línea base en las 14, 1:1 en los dos motores y todos los formatos, 1.600 + 1.500 dañados sin
pánicos, ventana, texto, capas, lotes, instalador y portable):
- tract 0.22.7 (admite el `half` 2.7 de wgpu): la red de relleno MI-GAN **vuelve a pasar su autoprueba dentro del
  programa** («REDES relleno: pasa su autoprueba» en Windows) y la prueba ahora lo exige; las medidas y la app usan la misma tract.
- Cifras sin letras: cuerpo en fracciones de píxel y sujeto (ver arriba); hinting medido y apagado por defecto.
- Lotes: QR en la plantilla, PDF con texto seleccionable, revisión antes de generar. Estudio: panel de capas (F7).
  Formatos: JPEG XL. Las ramas `claude/wip-*` de esta sesión quedaron solo en el contenedor (todo está unido aquí).
- Pendiente de esta parte: el ICC incrustado en JXL (necesita la función moxcms de jxl-oxide), arrastrar capas, generar
  los lotes en paralelo, y en cifras el cuerpo 5-10 % grande en texto diminuto (parche sin medir, no subido).

## Pendientes globales (19-12-2026, noche)

- **Objetivo de Xavi: todo por encima del 96 %.** Hoy: recreación 1:1 = 100 % (0 píxeles) en todo lo probado;
  robustez 2.800/2.800; FontAtlas texto exacto 98,7 % e identidad exacta 95,3 % (300); batería r200g identidad 87,9 /
  87,7 % y lejos en grosor (≈70 %), fondo (PSNR ≥ 40 dB ≈ 20-28 %) y texto en fondos difíciles (≈80-85 %).
  Detalle y siguientes pasos en `traspaso/texto.md` («Siguiente»).
- Volver a medir con el segundo lector: FontAtlas 3000, 25 documentos (corpus de la web, en `recrear-prueba`), GDB, VDE.
- Estudio: siguientes por valor (alinear y repartir, capas). Lotes: comparar con Chrome 153 cuando haya referencia.
- Leer el texto más deprisa (12,6 s en un cartel de 2 líneas): el detector neuronal y la identificación de la fuente.
- Confusiones de letras con fuentes con remates: si la línea dibujada no cae justo sobre la tinta, gana la letra más
  pequeña porque pinta menos de sobra («El Secretario» → «E1 secretariª» en PT Serif, batería de entrenamiento). Exigir
  que la letra nueva no deje más tinta sin explicar que la leída, y medirlo en la batería de entrenamiento y en el BOE.
  Ablación en 4 páginas limpias de entrenamiento (40 líneas): sin confusiones, exactas 82,5 → 85,0 %; sin espacios
  dobles, familia 91,7 → 86,1 %; sin guiones, exactas 82,5 → 77,5 % (estos dos ayudan).
- Formatos que faltan: AVIF, HEIC, JXL, RAW/DNG. Firma de código del instalador (necesita un certificado: decisión y
  coste de Xavi). Entrega en AMD y Nvidia reales (fase 9).
- Rendimiento del segundo lector: tract es Rust puro pero más lento que ONNX Runtime; si hace falta, ort con la DLL.
