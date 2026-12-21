# Precisión del texto (fase 4; objetivo de Xavi: todo por encima del 96 %)

Última actualización: 2026-12-21 (cifras sin letras). Commit de referencia: el de este archivo.

## Dónde está cada cosa

- `codigo/texto` (crate `recrear-texto`): lector (Tesseract 5.5.5 vía `tesseract-rs`), detección de documento
  (`doc.rs`), elección de tipografía (`afinar.rs`: criba de todas las caras del catálogo + afinado al subpíxel;
  `tipografia.rs`), capa editable (`editable.rs`, `svg_editable.rs`), fondo bajo el texto (`fondo.rs`),
  «Tipografía a medida» (`medida.rs`, `motor.rs`), PDF (`pdf.rs`, `pdf_doc.rs`, `sfnt.rs`), sesión para la app
  (`sesion.rs`: abrir, líneas, cambiar, pintar, SVG).
- `codigo/app`: botón «Editar texto», panel con una caja por línea (Enter aplica), exportar «SVG con texto
  editable». Prueba: `codigo/app/tests/texto.rs` (la corre `windows.yml`).
- `codigo/texto/src/bin/*`: pruebas y sondas (ver abajo).
- `pruebas/fase-4`: pruebas reales de la fase (app-texto, fuentes-sistema, pdf-y-tipografias, bateria, fontatlas,
  gdb, vde) y `herramientas/` (scripts de medida, comparación y bisección).
- `pruebas/benchmarks-texto`: resultados de los benchmarks de Xavi con README por benchmark.

## Compilar en Linux (para medir)

Tesseract: Windows usa 5.5.5 (compilado por `tesseract-rs`). En Linux, para igualarlo, se compiló Tesseract 5.5.5 +
Leptonica estáticos en `/tmp/work/t555` con su `.pc` en `/tmp/work/pc555` (la lib renombrada `libtesseract555.a`).
Si se pierde el contenedor: compilar 5.5.5 igual o usar el de sistema (5.3.4 lee casi igual, no idéntico).

    cd codigo/texto
    export PKG_CONFIG_PATH=/tmp/work/pc555/ CARGO_TARGET_DIR=/tmp/work/target_app
    nice cargo build --offline -j1 --release --bin <binario>     # 1,5–3 min por binario (LTO)
    # prueba de la app (5–16 min de compilación):
    cd ../app && cargo test -j1 --release --test texto --no-run
    RECREAR_PRUEBA_TEXTO_IMG=prueba/fase4/factura_0_003.png RECREAR_PRUEBA_SALIDA=/tmp/salida \
      RECREAR_FUENTES=<carpeta fuentes> RECREAR_TESSDATA=<tessdata> ./texto-<hash> --nocapture

Copiar cada binario a un nombre propio antes de usarlo (`cp target/.../prueba_vde /tmp/work/pvdeNN`) para poder
compilar mientras corre. Correr con `RECREAR_CPU_BASICA=1 OMP_THREAD_LIMIT=1`. La máquina tiene 4 núcleos y ~16 GB:
VDE y los 25 documentos usan ~3 GB cada uno; más de 4 trabajos a la vez acaban en OOM.

Fuentes y lector:
- app: `prueba/preparar_texto.py DESTINO` baja 215 familias libres de @fontsource (lista en
  `codigo/texto/fuentes_app.txt`, OFL/Apache/UFL, comprueba la licencia) y tessdata_fast eng+spa.
- catálogos de medida (en `/tmp/w`, se pierden): `fs` 114 familias (las de la web; batería y 25 documentos),
  `fs149` = fs + 35 OFL de FontAtlas, `fsv` las de VDE y PureDocBench, `ttf` TTF para la batería. Se rehacen con
  @fontsource (npm) igual que `preparar_texto.py`. tessdata en `/tmp/work/ocrx` (eng, spa).

## Benchmarks: cómo correr y medir

| Benchmark | Binario | Medida | Datos |
|---|---|---|---|
| 25 documentos (corpus de la web) | `prueba_documento FUENTES TESSDATA DOCS SALIDA` | `herramientas/evaldoc/comparar.py DOCS SALIDA WEB` | `recrear-prueba/tests/corpus/documentos`; salida web en `webout/documento` |
| Batería de 10 propiedades | `prueba_bateria FUENTES TESSDATA b200 SALIDA [casos]` | `bateria/medir.py b200 SALIDA TTF --variante af --salida x.json`, `herramientas/tabla.py` | se genera con `bateria/gen.py` (200 casos, train/holdout) |
| FontAtlas 300 (control rápido) | `prueba_fontatlas FUENTES TESSDATA bench/fa_sub salida.jsonl` | `herramientas/fa_cmp3.py antes.jsonl ahora.jsonl` | muestra de 300 de las 3000 |
| FontAtlas 3000 | ídem con `bench/fa` | `fontatlas/fa_medir.py` | FontAtlas-100K (CC BY 4.0) |
| VDE 380 | `prueba_vde FUENTES TESSDATA bench/vde/img SALIDA D0 D1` (en trozos) | `vde/vde_medir.py IMG SALIDA`, `herramientas/vde_medir2.py` (añade lectura del objetivo y caso a caso) | VDEBench (sin licencia declarada: solo para medir, nunca en el repo) |
| PureDocBench | `sonda_detect` página a página | `herramientas/pdb_medir.py` | `herramientas/pdb_bajar.sh` |
| GDB typography | `prueba_fontatlas` sobre plantillas | `gdb/g1_medir.py`, `gdb/g23_medir.py` | lica-world/GDB |
| Fuentes de Windows | `genera_sistema` + `prueba/fuentes_sistema.py` | en `texto-windows.yml` | Windows real |

Sonda de una página: `FIT=1 DOC=<catálogo> SALIDA=<dir> sonda_detect <tessdata> <imagen>`; familias acertadas
frente a la verdad de un documento: `herramientas/fam.py <doc> <dir>`.

## Segundo lector (19-12-2026): PP-OCRv5 + Tesseract, decide el dibujo

`lector_nn.rs`: PP-OCRv5 latín (PaddleOCR, Apache 2.0) en ONNX, ejecutado con tract (Rust puro, sin DLL). Tesseract
sigue localizando las líneas; en `doc::afinar_fila_err`, si PP-OCR lee otra cosa, `afinar::otra_lectura` elige la
fuente para esa lectura (criba completa) y gana la lectura cuyo dibujo cae mejor sobre la tinta (`errores` + `mejora`).
Los modelos van en `modelos/` junto al .exe (o `RECREAR_MODELOS`); `prueba/preparar_texto.py` los baja con revisión fija
y SHA-256. Sin ellos la app funciona solo con Tesseract. `RECREAR_SIN_LECTOR_NN=1` lo apaga; `RECREAR_DEPURA_LECTOR=1`
imprime cada arbitraje. Si no se encuentra ninguna línea, `detect_doc` lee la imagen como una línea (PSM 7;
`RECREAR_SIN_LINEA_SOLA`). `prueba_fontatlas` mide ahora exactamente el paso de la app (`doc::afinar_fila_err`).

Probado y descartado (con datos, FontAtlas 300): tessdata_best (lee peor: 89,7 % frente a 92,7 %); un modelo de
desenfoque en la comparación final de candidatos (2 fallos nuevos, ninguna mejora).

## Resultados (19-12-2026, entrenamiento / reserva, catálogo de 215 familias, Tesseract 5.3.4 en Linux)

- FontAtlas 300 (una de cada 10 de la muestra de 3000): identidad exacta (familia + grosor + cursiva)
  **95,3 %** (94,9 / 95,8), antes 92,0 %; texto exacto **98,7 %** (98,1 / 99,3), antes 92,7 %; identidad con el texto
  bien leído 95,9 %. Fallos que quedan: grosores vecinos en textos cortos, pares casi idénticos (Heebo/Roboto,
  Open Sans/Noto Sans) y caligráficas tomadas por sans finas cursivas.
- **FontAtlas 3000**: identidad exacta **94,3 / 93,5 %** (antes 88,8 / 89,0), texto exacto **97,6 / 97,0 %** (antes
  88,8 / 88,6). Las confusiones que quedan son sobre todo el mismo diseño con otro nombre (Lato/Carlito, Archivo
  Black/Archivo 900, Heebo/Roboto, Open Sans/Noto Sans).
- Batería r200g (200 casos nuevos, 215 familias): fuente exacta **87,9 / 87,7 %** (método de la web 63,4 / 58,4),
  interletraje 88,7 / 88,1, línea base 87,9 / 87,3, Hausdorff 80,0 / 76,4, grosor ±2 % 69,4 / 73,0, espaciado
  75,8 / 77,2, sustitución 0 px fuera 81,4 / 76,0, PSNR ≥ 40 dB 28 / 19, texto exacto 85,2 / 79,8
  (`pruebas/benchmarks-texto/bateria/r200g_tabla.txt`). Lo más lejos del 96 %: grosor, fondo y fondos difíciles.
- Factura de la prueba: «Alcaraván», «E14369887» y «4.407,50» ahora bien leídos (antes sin tilde y con dos errores).
- FontAtlas: en algunas familias la etiqueta es otra versión de la fuente (Yanone Kaffeesatz, Cormorant Garamond: su
  400 la dibuja mucho mejor nuestra 600); cuentan como fallo en la cifra estricta.
- Las cifras anteriores (catálogo de 114/149 familias, solo Tesseract): batería identidad 91,2 / 84,4 %; FontAtlas
  3000 88,8 / 89,0 %; 25 documentos 83,7 %; GDB typography-1 59,1 / 61,2 %; VDE texto correcto 75,1 / 74,4 %.
  La batería, FontAtlas 3000, GDB y VDE hay que volver a medirlos con el segundo lector (ver «Siguiente»).

## Cómo medir aquí (Linux) con el segundo lector

    python3 -I prueba/preparar_texto.py DATOS        # fuentes, tessdata y modelos (en este entorno github.com/raw da
                                                     # 403: tessdata del paquete tesseract-ocr-eng/spa, mismos archivos)
    export RECREAR_MODELOS=DATOS/modelos OMP_THREAD_LIMIT=1 RECREAR_CPU_BASICA=1
    prueba_fontatlas DATOS/fuentes DATOS/tessdata bench/fa_sub salida.jsonl   # FontAtlas 300 (bench/fa: 3000)
    python3 bateria/gen.py --fuentes TTF --salida b200 --n 200                 # TTF: los woff2 pasados a TTF (fontTools)
    prueba_bateria DATOS/fuentes DATOS/tessdata b200 SALIDA

## Interruptores útiles (variables de entorno)

`RECREAR_SIEMPRE_LIMPIA` (limpieza de tinta siempre, como antes de a95fccc), `RECREAR_DEPURA_LIMPIO` (imprime por qué
un fondo cuenta como limpio), `RECREAR_SIN_ARMONIA` (sin «una familia por documento»), `RECREAR_SIN_CAJA`,
`RECREAR_SIN_BANDA`, `RECREAR_SIN_FONDO_LOCAL`, `RECREAR_SIN_CLAVE`, `RECREAR_SIN_UNION`, `RECREAR_SIN_CRIBA`,
`RECREAR_SIN_AFINAR`, `RECREAR_SISTEMA` (añade fuentes instaladas), `RECREAR_DEPURA_TINTA=prefijo` (tinta en PGM).

## Siguiente

1. Volver a medir con el segundo lector la batería (200), FontAtlas 3000, los 25 documentos, GDB y VDE, entrenamiento y
   reserva por separado.
2. Grosor: los fallos que quedan en FontAtlas son grosores vecinos en textos cortos; medir el grosor del trazo (mediana
   de la transformada de distancia) frente al de cada candidato antes de decidir.
3. Caligráficas (Allura, Dancing Script) tomadas por sans finas cursivas: la tinta de los trazos enlazados.
4. ~~Detección de líneas con PP-OCR (det.onnx)~~ hecho el 20-12 (fase 1 de benchmarks, abajo). Queda medir VDE y
   PureDocBench real_degraded con el detector.

## Fase 1 de benchmarks (20-12-2026): OTR, TextEdit y WhatFontIs

Método, scripts y resultados: `pruebas/benchmarks-texto/fase1/README.md`. Lo que añadió a la app:

- `detector_nn.rs`: detector de texto PP-OCRv5 mobile det (ONNX oficial de PaddlePaddle, Apache-2.0) con tract; posproceso
  DB como PaddleOCR; mira la imagen con el lado largo a 1600 px (RECREAR_DET_LADO para medir otras escalas). Su mapa de
  probabilidad se guarda (`Mapa`, en la escena: `EscenaDoc::prob_texto`) y sirve también al borrar.
- `doc.rs::lineas_detector`: las cajas del detector que Tesseract no ve se leen con el segundo lector y se añaden (0,5
  de confianza desde tres letras); si Tesseract solo leyó trozos de esa línea y el detector lee claramente más, la del
  detector los sustituye. `quitar_sin_texto`: fuera las líneas cortas de Tesseract donde el detector no ve texto.
- `relleno_nn.rs`: MI-GAN (Picsart AI Research, MIT) rellena lo que tiene dibujo o textura detrás de las letras borradas;
  lo liso sigue con la continuación armónica. `fondo.rs::contexto` le da un cuadrado de contexto alrededor del hueco.
- `fondo.rs::linea_prep`: si las letras ajustadas no cubren el núcleo del texto que ve el detector (el ajuste falló),
  el hueco suma lo que el detector marca como texto en la caja.
- `lector_nn::limpiar_avx`: VZEROUPPER tras cada ejecución de tract (sin él, la recreación siguiente iba hasta 10 veces
  más lenta).
- `afinar::filtro` en tiempo constante por píxel (van Herk/Gil-Werman): el afinado con letras de 335 px pasó de 223 s a
  39 s con la misma salida.
- Herramientas: `prueba_edicion` (borrar o cambiar como la app; RECREAR_VARIANTES compara variantes de la misma
  recreación), `sonda_lectura`, `sonda_det`, `sonda_relleno`, `sonda_tiempos`.

Siguientes pasos que salieron de las pruebas (con el caso que lo demuestra):
1. **Letras con borde grueso** (OTR_easy_0d5e81e9, «A group of people…»: blancas con borde verde oscuro): el ajuste toma el
   blanco, el borde queda fuera del hueco y el relleno lo usa de contexto (bloque oscuro). El mapa del detector no sirve
   para el borde (se concentra en el centro del texto). Hace falta medir el grosor del borde alrededor de las letras
   ajustadas (anillo de color uniforme distinto del fondo de verdad) y sumarlo al hueco. Probado y retirado: un anillo
   comparado con lo de 10-15 px (con líneas apiladas, eso también es borde) y «dentro/fuera» del mapa del detector.
2. **Varias líneas borradas una a una**: cada relleno ve el texto de las vecinas que aún no se han borrado. Probado:
   volver a rellenar con la red las líneas ya borradas de alrededor junto con la nueva (unifica, pero sin el punto 1 no
   mejora la medida); hay que medirlo en entrenamiento cuando el 1 esté.
3. **Fuente en fotos difíciles** (WhatFontIs): con el texto bien leído, la familia acierta ~75 %; en «hard» (sombras,
   brillos, desenfoque) mucho menos. La criba compara con la tinta limpia; en fotos haría falta la tinta con sus efectos.

Interruptores nuevos: `RECREAR_SIN_DETECTOR_NN`, `RECREAR_SIN_RELLENO_NN`, `RECREAR_SIN_HUECO_DETECTOR`,
`RECREAR_HUECO_DETECTOR_SIEMPRE`, `RECREAR_SIN_FILTRO_DETECTOR`, `RECREAR_DET_ANGULO_TINTA`, `RECREAR_DEPURA_DETECTOR`,
`RECREAR_DEPURA_FONDO=carpeta`.

## Fase 2 de benchmarks (20-12-2026): BOE-ES, LICA y batería de documento

Método, scripts y resultados: `pruebas/benchmarks-texto/fase2/README.md`. Todo se mide como la app
(`prueba_fontatlas` con `RECREAR_COMO_APP`: doc_fit afina cada línea y armoniza el documento) y cada fallo se buscó en
páginas de entrenamiento con `sonda_elegir` hasta dar con su causa. Lo que añadió a la app:

- `afinar::errores_letra` (+`_area`): cada letra se prueba en su sitio, con las demás quietas y medida alrededor de ella;
  `confusiones` la usa (antes, dibujando la línea entera otra vez, en líneas largas ganaban las letras más anchas).
  `l_o_i`: la l y la I por la palabra si el dibujo no decide. Marcas (tildes, eñes, carones) solo con su tinta (60 % de
  su área), sin tildes de más en mayúsculas. «x» entre números es «×». Filtro: sin correcciones si la línea dibuja mal
  (diferencia por píxel de línea > 0,03, `RECREAR_CONFUSIONES_TOPE`).
- `elegir_en`: la fuente leída también entra desde la colocación de la criba (no solo desde la lectura).
- Justificado: los recortes cuentan el espacio entre palabras; `linea_lim` reparte el ancho en ese espacio (`justo`).
- `cribar`: con fondo limpio, la caja leída limpia la tinta solo si el recorte trae otra línea o una raya (tinta de más
  de 1,45 cuerpos); `RECREAR_CAJA_LIMPIA` siempre, `RECREAR_SIN_CAJA_LIMPIA` nunca.
- `espacios_dobles`: espacios de más medidos en la tinta («Sec. III.   Pág.»), y otra vez la fuente con ellos.
- `guiones`: el largo del guion medido en la tinta frente a los de la propia fuente, antes de nada.
- Escala horizontal: `Cara::escalada`, `Fuente::esc`, `Caja::esc`; `afinar::probar_escala` en `armonizar_nativo`
  (familia del documento estrechada, si dibuja un 10 % mejor); SVG como `matrix(k 0 0 1 …)`; Estudio la enseña.
- `tramos_estilo` + `doc::partir_estilos`: una línea con palabras de otro estilo se parte en tramos con su cara; si la
  mayoría prefiere otra cara, cambia la línea entera.
- `color_cobertura`: color por mínimos cuadrados con la cobertura en letra fina; si el color cambia, otra vez la fuente.
- Velocidad: `lineas_detector` no relee lo cubierto; segunda lectura sin recribar si cambia pocas letras;
  `afinar_documento` (criba completa en líneas representativas). `RECREAR_DEPURA_TIEMPOS` da los tiempos por paso.
- Herramientas: `sonda_elegir` (con `SONDA_CAJA`, `SONDA_ESCALA_CON`, `SONDA_ESPACIOS`, `SONDA_GUIONES`, `SONDA_TRAMOS`,
  `SONDA_DIBUJO`), `bateria2_generar.py` (páginas de documento sintéticas en formato BOE-ES).

Interruptores nuevos (todos quitan algo que va por defecto): `RECREAR_CONFUSIONES_LINEA`, `RECREAR_CRIBA_FILTRA`,
`RECREAR_SIN_JUSTO_AFINAR`, `RECREAR_SIN_CAJA_RECORTE`, `RECREAR_SIN_ESCALA_H`, `RECREAR_SIN_ESPACIOS_DOBLES`,
`RECREAR_SIN_GUIONES`, `RECREAR_SIN_TRAMOS`, `RECREAR_SIN_COLOR_COBERTURA`, `RECREAR_SIN_RECOLOR`, `RECREAR_DETECTOR_RELEE`,
`RECREAR_LECTURA_CRIBA`, `RECREAR_SIN_CRIBA_DOC`; depuración: `RECREAR_DEPURA_CONFUSIONES`, `RECREAR_DEPURA_ARMONIA`,
`RECREAR_DEPURA_TRAMOS`, `RECREAR_DEPURA_TIEMPOS`.

Resultados (reserva, la app de antes → la de ahora): BOE pista limpia exactas 90,4 → 98,4 %, familia 90,8 → 99,3 %,
grosor 89,9 → 99,1 %, cuerpo 93,9 → 99,8 %; pista digital familia 60,9 → 83,9 %, cuerpo 70,1 → 85,6 %, grosor 59,7 →
52,4 % (una página muy degradada lee todo el Arimo 400 como 600/500); LICA color 75,3 → 83,8 %. Detalle en el README de la
fase 2.

Siguientes pasos que salieron de las pruebas:
0. Grosor en páginas degradadas: en la página de la tabla de cambios digital todo el Arimo 400 sale 600 o 500 (la tinta
   borrosa parece más gruesa). Dibujar con el desenfoque de la página lo empeoró; probar a medir el grosor del trazo con la
   tinta de las letras ya colocadas (su mediana frente a la del 400 y del 700) y un grosor por documento.
1. Texto girado en diseños (LICA «girados»: la mitad se encuentra): leer con el giro del detector y afinarlo.
2. Familias casi iguales (Open Sans / Noto Sans) y fuentes que el catálogo no trae (Chewy, Sue Ellen Francisco): el
   catálogo y, para las que no están, la más parecida que dibuje igual.
3. «1.» frente a «I.» al comenzar un apartado, y el ordinal «ª» leído «2»: el dibujo casi no los separa.
4. Velocidad: el afinado sigue siendo lo más caro (los afinados cortos de las 30 candidatas de la criba).

## Cifras: el cuerpo y la familia de las líneas sin letras (21-12-2026, noche)

`doc::fuente_de_lo_corto` (líneas sin letras: coordenadas, importes, fechas) votaba la familia casi al azar: el cuerpo salía
de `alto_letra` (alto entero de la banda, que cuenta la coma, la barra de una fecha y las filas suavizadas) partido por el
alto del «0», un 10-20 % grande, y el afinado (solo ±4 % de cuerpo) daba None con casi todas las familias (3,0 para todas).
Cambios (solo en esas líneas; `rayas`, `alto_letra`, `sin_raya`, `linea_lim` y el dibujo de la página no cambian):

- `doc::alto_tinta_frac` / `alto_dibujado` / `alto_columnas`: en cada columna, de la primera a la última fila con tinta
  (más de media), las de dentro enteras y las de los bordes por su tinta; percentil 80 de las columnas. Se mide igual en
  la tinta (banda y columnas de `rayas`, papel p90 y tinta p2) y en el texto entero dibujado, y el cuerpo sale de escalar
  dos veces. Primero se probó el tramo seguido que pasa por el centro: en cifras redondas el centro cae en un trazo
  horizontal o en un hueco (Arimo a 21 px medía 7 px) y se retiró.
- `afinar::linea_opc` con `Opc { sujetar, solo_xy, trazo }`: `sujetar` deja el cuerpo dentro de ±lim en vez de dar None.
  `linea_lim` llama a `linea_opc` con las opciones por defecto (igual que antes para todas sus llamadas).
- Hinting solo para comparar: `fuentes::Trozo::contorno_hint` (skrifa 0.50, la de read-fonts 0.47; motor por defecto
  AutoFallback, destino suave normal; una HintingInstance por cuerpo en 1/64 px y caché de contornos) y
  `Cara::trazo_hint`. En la votación, con cifras de 9 a 20 px de cuerpo (alto fino / 0,72), el cuerpo se prueba en pasos de
  0,25 px dentro del margen con origen continuo (`solo_xy`). La página y lo exportado siguen con `trazo`/`trazo_ws`.
- Interruptores: `RECREAR_CORTO_ALTO=viejo` (el cálculo de antes), `RECREAR_CORTO_HINTING=1` (enciende el hinting, apagado por defecto), `RECREAR_CORTO_LIM` (0,04).

Medido con la batería de cifras (48 páginas × 2 pistas, `cifras_generar.py --n 48` con el catálogo de 215 familias;
Tesseract 5.3.4; 577 líneas sin letras por pista y parte). Línea a línea (cifras_medir.py), antes (389a613) → (a) alto fino →
(a)+(b) hinting, entrenamiento:

| pista | familia | grosor | cuerpo ±5 % | cuerpo ±10 % |
|---|---|---|---|---|
| limpia | 62,8 → 70,4 → **75,6** | 79,8 → 87,7 → 87,2 | 66,8 → 74,5 → **78,3** | 82,9 → 89,5 → **90,8** |
| digital (JPEG) | 55,8 → **71,2** → 67,8 | 79,7 → 88,4 → 88,4 | 55,1 → 68,0 → 68,0 | 69,3 → 81,5 → 81,7 |

Reserva completa (24 páginas por pista, 582 líneas sin letras por pista; nunca usada para afinar), antes (389a613) →
(a) alto fino → (a)+(b) hinting:

| pista | familia | grosor | cuerpo ±5 % | cuerpo ±10 % |
|---|---|---|---|---|
| limpia | 58,7 → **67,6** → 64,1 | 80,4 → **85,0** → 83,2 | 66,5 → **76,2** → 75,7 | 79,3 → 87,6 → 87,6 |
| digital | 49,5 → **68,7** → 61,2 | 70,4 → **90,7** → 89,1 | 53,4 → **71,7** → 71,6 | 73,4 → 85,3 → 86,8 |

Votación por página en la reserva (cifras_votar.py, regla de la app): familia 29,8 → 66,0 % (a) / 59,6 % (a)+(b); grosor
76,6 → 87,2 / 83,0 %. Decisión (con lo de entrenamiento: empate en la votación y pérdida en JPEG): **el hinting queda
apagado por defecto** (`RECREAR_CORTO_HINTING=1` lo enciende); el alto fino y el cuerpo sujeto se quedan.


Reserva (20 páginas de la pista limpia, lo que dio tiempo): familia 64,7 → 66,7 %, grosor 87,6 → 90,0 %, cuerpo ±5 %
68,4 → 74,7 %, ±10 % 79,3 → 86,4 %; en reserva la familia sube mucho menos: falta medirla entera.
Votación por página (`cifras_votar.py`, entrenamiento, la regla de la app «media abs con preferencias»): familia 34,8 % →
74,5 % → 74,5 %, grosor 82,6 → 93,6 → 93,6 %. `rel` empata con `abs` y `borrosa` queda por debajo: la votación sigue con la
diferencia a secas. Líneas con letras: idénticas antes y después (factura, estudio y plano de la prueba; 58 líneas con
letras de la batería; en factura, estudio, plano y las 2 páginas de entrenamiento × 2 pistas de
`bateria2_generar.py`, 81 líneas con letras).

Pendiente:
- El hinting gana en limpia (+5,2 familia) y pierde en JPEG (−3,4): falta decidirlo por página (ruido o bloques de JPEG)
  y medir en reserva.
- El cuerpo sale un 5-10 % grande en letra muy pequeña (Tinos 11 px → 12,1; Cousine 14 → 14,7): ajustada a los píxeles,
  la cifra de 7,3 px mide 8. Probado sin medir (no dio tiempo a compilarlo con el cerrojo de cargo compartido): que el
  cuerpo lo decida la comparación con hinting en un margen de ±0,9 px de alto y que la página se quede ese cuerpo.

## Historial reciente

- a95fccc: la limpieza de la tinta (fondo local, clave de color, caja leída, banda) solo con fondo sucio
  (`afinar::fondo_limpio`: color apartado, saltos en el borde, textura rugosa). carta_3_016 14→19/21,
  factura_4_023 26→29, factura_3_018 +4; carta_4_021 −3 y cv_4_022 −6 (fotos con brillos de color que pasan por
  limpias: pendiente). FontAtlas 273=273; batería igual en identidad.
- 231d87c: una familia por documento (armonía), margen de cuerpo de la criba, «—» sin caerse.
- 07bbf79: unión de gpu-fase5.

La rama de trabajo `texto-trabajo` (canal entre columnas, texto largo sin aplastar espacios) ya está unida a `main`.
