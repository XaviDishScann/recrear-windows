# Pruebas y métricas

[Inicio](../README.md) · [Compilación](../COMPILAR.md) · [Guía de uso](uso.md)

Ejecuta los comandos en PowerShell desde la raíz del repositorio. Utiliza un destino nuevo para cada recorrido.

## Curvas ornamentales

Después de [preparar el paquete](../COMPILAR.md#paquete-de-escritorio), ejecuta el siguiente recorrido con la imagen de ejemplo.

```powershell
$entrada = (Resolve-Path '.\docs\ejemplos\Rosa.png').Path
$salida = Join-Path $PWD ('salida\curva-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path '.\salida' -Force | Out-Null
$argumentos = '--probar-ornamento "' + $entrada + '" "' + $salida + '"'
$p = Start-Process -FilePath '.\entrega\Recrear.exe' -ArgumentList $argumentos -WindowStyle Hidden -Wait -PassThru
if ($p.ExitCode) { throw "La prueba falló. Revisa $salida\error.txt" }
Get-Content -Raw -LiteralPath "$salida\control.json" | ConvertFrom-Json
```

El motor recibe los píxeles de la imagen. Estima el centro y el orden de simetría, compara frecuencias y refina la geometría sobre el contorno a resolución original. Genera una curva de dos armónicos cuando el resultado es compatible. Una misma figura admite varias ecuaciones equivalentes.

El recorrido guarda `Curva.recrear`, cierra la sesión y comprueba la ecuación, el historial y los píxeles al abrirla. También exporta `Curva.png` y `Curva.svg`, verifica el trazado, prueba deshacer y rehacer y repite el ajuste mediante los atajos del editor.

- **F1 de trazo** mide el solapamiento de las máscaras de tinta. Se divide el doble de la intersección por la suma de sus áreas.
- **F1 de borde** aplica la misma fórmula a los píxeles de tinta que tienen al menos un vecino horizontal o vertical fuera de ella.

La referencia usa el 50 % del contraste estimado y el render vectorial el 50 % de opacidad. Se compara a la misma coordenada, sin tolerancia espacial. Los píxeles de fondo compartidos quedan fuera del cálculo.

## PDF híbrido y bandas

En el lienzo, coloca una foto y pulsa **G**. Activa **Banda ornamental**,
cambia el número de trazos y exporta con **PDF · Conservar curvas**. El
tamaño de la página equivale al del lienzo a 300 ppp, pero los trazados
no tienen una resolución fija. El texto del lienzo se convierte a contornos.

El recorrido `--probar-unificado` comprueba que el PDF mixto contiene tanto
una imagen como operaciones de curva, en la página o en un Form XObject.
Comprueba además en un visor independiente que una capa con perspectiva se
rasteriza sin convertir las demás. En modo de fusión distinto de Normal, el
exportador vectorial se desactiva explícitamente: usa el PDF de composición
en píxeles. La opción vectorial no importa ni reconstruye por sí sola la
geometría de un PDF cargado como imagen.

## Texto y comparación de imágenes

El ajuste de fuentes mide la semejanza de la tinta. El contador de Estudio compara el RGB del lienzo con el original, incluidas las ediciones. El control de reapertura compara la edición guardada con la edición recuperada. Estas tres medidas responden a preguntas diferentes.

## Controles especializados

Las pruebas de límites con referencias y las de proyectos de Estudio requieren entradas propias. Para repetirlas, guarda una imagen opaca y su máscara en `datos/Piezas.png` y `datos/Piezas-limites.png`. Para probar la reapertura usa `datos/Galeria.recrear`. La carpeta `datos/` está excluida de Git.

## Comprobar las uniones y el registro del piloto

En PowerShell, con la versión completa y sus dependencias, puedes puntuar la separación inicial de Piezas sin aplicar correcciones. El cálculo de la partición termina antes de leer la referencia.

```powershell
$d = '.\entrega'
$salida = Join-Path (Resolve-Path .\salida) ('limites-' + [guid]::NewGuid().ToString('N') + '.json')
$proceso = Start-Process -FilePath "$d\Recrear.exe" -ArgumentList ('--comparar-limites "'+$d+'\..\datos\Piezas.png" "'+$d+'\..\datos\Piezas-limites.png" "'+$salida+'" 32 solapes 1') -WindowStyle Hidden -Wait -PassThru
if ($proceso.ExitCode) {throw 'Falló la comparación'}
Get-Content -Raw -LiteralPath $salida | ConvertFrom-Json | Select-Object f1_exacto_pct, f1_interior_pct, tp_int, fp_int, fn_int, distintos
```


Las pruebas de la biblioteca cubren los límites oscuros, la confirmación de retrocesos, el orden alternado, la exportación del piloto, los criterios de avance y la protección del registro en escrituras simultáneas. `RECREAR_PILOTO` puede apuntar a una carpeta de prueba aislada. El registro no contiene los documentos.

## Verificar un proyecto de Estudio

Con PowerShell y la aplicación completa, abre el mismo proyecto en dos procesos. El segundo proceso recibe el archivo escrito por el primero. El script compara el lienzo RGBA y el SVG editable. Comprueba también que el proyecto de entrada sigue intacto. Cada corrida deja una carpeta nueva en `salida`.

```powershell
$d = '.\entrega'
& .\herramientas\verificar_proyecto.ps1 -Programa "$d\Recrear.exe" -Proyecto ".\datos\Galeria.recrear"
```

Para cotejar también con una captura independiente anterior al guardado, indica `-Referencia` con una carpeta que contenga `edicion.rgba` y `texto.svg`. El modo `--autoprueba` de proyectos escribe `reabierto.recrear` en la carpeta de prueba. El contador de diferencias de la vista compara con la imagen original y puede ser distinto de cero en una edición correcta.

## Verificar los porcentajes del identificador

Los tests normales de `cargo test --release --lib` cubren la validación de las URL, la lectura de resultados de la API, las mediciones de tinta, la invalidación de respuestas antiguas y los límites de redondeo. Las pruebas con muestras de catálogo están separadas y se ejecutan con las dependencias de Windows descritas arriba.

Para repetirlas, asigna `RECREAR_TESSDATA` a la carpeta de idiomas de la distribución. Define `RECREAR_PRUEBA_WFI` con una carpeta que contenga los seis PNG públicos del [primer ejemplo de respuesta](https://www.whatfontis.com/API-identify-fonts-from-image.html). Los nombres locales son `publica0.png`, `publica1.png`, `publica2.png` para Abril Fatface, y `publica3.png`, `publica4.png`, `publica5.png` para Lilatia, en el orden image, image1 e image2. Mantener estos nombres numéricos evita que Windows confunda los archivos de mayúsculas y minúsculas.

```powershell
cargo test --manifest-path codigo/app/Cargo.toml --release --lib --offline --locked -- --ignored muestras_publicas panel_muestra_porcentajes --nocapture
```

La prueba adicional `panel_descarga_publica` usa únicamente los PNG públicos de ejemplo y requiere conexión. No consume consultas de identificación. La API de reconocimiento sigue requiriendo el envío explícito del recorte con la clave desde la interfaz.

## Verificar el grosor tipográfico

Al empaquetar, conserva `variables` junto a `fuentes`. Los archivos de origen están en `codigo/app/variables` con licencias y un manifiesto de rangos y sumas SHA-256. El ajuste usa el eje OpenType `wght` tanto para componer la línea como para dibujar sus contornos.

Desde el directorio de distribución, ejecuta la prueba con el ejemplo de dos líneas.

```powershell
.\Recrear.exe --autoprueba .\Ejemplos\Texto.png .\prueba-grosor --grosor
```

Revisa `informe.json`, `grosor.txt`, los PNG por peso y `Inter-405.35.svg`. La prueba compara el repintado incremental con el lienzo completo y comprueba que deshacer y rehacer conserven el peso. Los SVG de Lato ejercitan el ajuste geométrico de una fuente estática.

Para probar la comparación, usa la opción `--autoprueba .\Ejemplos\Texto.png .\prueba-zoom --inspeccion`. Se simula la ampliación y el arrastre del divisor y se guardan `ventana.png` e `inspeccion.txt`. Añade `--segundo-plano` para evitar que la ventana de prueba tome el foco. Usa `--grosor --inspeccion` en conjunto para practicar esos mismos gestos en Estudio. La prueba también verifica que la línea de texto permanezca seleccionada.

Con `--grosor` revisa `tipografia.csv`. Cada fila compara dos exportaciones con el lienzo editado a la resolución de la imagen de prueba. `editable_rgb` y `curvas_rgb` cuentan píxeles RGB distintos sin tolerancia y `maximo_curvas` es la mayor diferencia absoluta de un canal en la versión a curvas. Compara también `Inter-405.35-curvas.svg` con `Inter-405.35.png`. Las cifras de `informe.json` sobre la recreación inicial corresponden a otra medición.

Desde la raíz del repositorio se puede ejecutar `python herramientas/verificar_tipografia.py RUTA_DE_PRUEBA` sobre la carpeta generada con el ejemplo `Texto.png`. Falla si falta una prueba de Inter o Lato, se pierde el texto editable o una copia en curvas difiere del lienzo. El parámetro opcional `--sin-fuentes` usa Pillow y resvg-py para abrir el SVG en curvas de Inter 405,35 sin cargar fuentes del equipo y compararlo con el PNG a escala nativa. La verificación mide la coherencia de la edición dentro de este ejemplo. Otros rasterizadores pueden suavizar los bordes de manera diferente.

Añade `--exigir-98` para hacer fallar la prueba si algún SVG editable tiene más del 2 % de píxeles RGB distintos en el lienzo completo. Se comparan enteros antes de calcular porcentajes. Esta serie usa la primera línea del ejemplo y las fuentes disponibles en el equipo. Es independiente del piloto de variantes con rotación y desplazamiento. La comprobación externa de `--sin-fuentes` solo corresponde al SVG en curvas.

## Compilar solo la interfaz de capas

Desde PowerShell, con las herramientas del compilador en PATH, ejecuta lo siguiente.

```powershell
$env:CC_x86_64_pc_windows_msvc = 'clang-cl'
$env:CMAKE_TOOLCHAIN_FILE = (Resolve-Path 'herramientas/recrear-msvc.cmake').Path.Replace('\', '/')
$env:TURBOJPEG_SOURCE = 'vendor'
cargo build --release --locked --manifest-path codigo/app/Cargo.toml --bin recrear-app --features solo-capas
```

El binario de `codigo/app/target/release` abre la interfaz dedicada y usa muestreo 1× para PDF y SVG. Usa el mismo código de lectura que la aplicación completa. Mantén las mismas fuentes disponibles al comparar documentos entre equipos. El modo por lotes abre una página y guarda una copia nueva. En este ejemplo se solicitan hasta ocho capas de la primera página.

```powershell
$proceso = Start-Process -FilePath '.\codigo\app\target\release\recrear-app.exe' -ArgumentList '--capas "entrada.pdf" "salida.psd" 8 1' -Wait -PassThru -WindowStyle Hidden
if ($proceso.ExitCode) { throw 'No se pudo exportar el PSD.' }
```

El argumento `--capas` usa **Objetos**. Sustitúyelo por `--capas-regiones` para usar **Regiones**. Los PSD generados por esta versión se reabren con sus capas existentes. La cantidad solicitada se aplica al separar imágenes planas.

Para medir la separación por **Objetos** en memoria, sustituye los argumentos por `--medir-capas "entrada.jpg" "medicion.json" 8 1`. El JSON contiene el método aplicado, el tamaño del lienzo, la cantidad de píxeles distintos, huecos y solapamientos, los tamaños de las capas menor y mayor y las huellas de los datos RGBA y de la partición. La medición se refiere a la página rasterizada y deja fuera la interpretación semántica de objetos.

El comando `recrear-app.exe --medir-cruces "entrada.png" "cruces.json" 8 1` mide la separación de discos y bandas curvas. Admite de 3 a 64 capas. El campo `metodo` indica si el detector geométrico encontró cruces o si se aplicó Objetos. Las huellas permiten comparar ejecuciones. Para medir la precisión de los límites se necesita una anotación de referencia independiente.

### Comparar los límites con una referencia independiente

```powershell
recrear-app.exe --comparar-limites "foto.jpg" "etiquetas.png" "resultado.json" 2 detalle 1
recrear-app.exe --comparar-limites "escaneo.png" "etiquetas.png" "resultado.json" 8 variacional 1 600
```

Tras la ruta de salida se pueden indicar el máximo de capas, el método (`objetos`, `regiones`, `cruces`, `detalle`, `variacional`, `interiores` o `figura`), la página desde 1 y los píxeles por pulgada. Los valores predeterminados son 8, `objetos`, 1 y escala desconocida. Para `figura` elige 2 capas. Para `interiores` elige de 2 a 64. El programa calcula la partición antes de abrir la referencia. El PNG debe tener colores de etiqueta opacos a resolución nativa, sin suavizar los bordes.

El F1 exacto se calcula como `2 × TP / (2 × TP + FP + FN)`. Se puntúan los pares de vecinos interiores que cambian de etiqueta en horizontal o vertical. Cada par cuenta una vez. El resultado se expresa como porcentaje en `f1_exacto_pct`. El campo `cumple_98` usa los conteos enteros originales y queda nulo si ninguno de los dos mapas presenta límites. Esta medida no evalúa el nombre del objeto, las zonas ocultas ni la fidelidad cromática.

El bloque `por_region` empareja etiquetas uno a uno maximizando su intersección total. Cuenta el fondo y las etiquetas sin pareja. Los identificadores ordinales empiezan en 1 según el primer píxel de cada clase en orden de lectura. Una frontera compartida pertenece a los dos perímetros individuales y solo se cuenta una vez en el F1 global. Si hay más de 65 etiquetas en algún mapa se omite el emparejamiento y se mantiene el F1 global.

Las distancias se calculan aparte entre los puntos medios de las aristas. Se usa la [transformada euclídea de Felzenszwalb y Huttenlocher](https://theoryofcomputing.org/articles/v008a019/) en ambas direcciones. La malla duplicada permite trabajar con cuadrados de distancias enteros hasta la raíz final.

- `distancia_media_px` promedia todas las distancias al borde más próximo, ponderadas por el número de aristas de cada dirección.
- `hd95_px` toma el mayor de los dos percentiles 95 direccionales por rango superior. `hausdorff_px` toma el máximo absoluto.
- Si algún mapa carece de aristas, las distancias son nulas en JSON. Con escala explícita se añaden `ppp_declarados` y las medidas en `_mm`, multiplicadas por `25,4 / ppp`. La conversión supone píxeles cuadrados y una escala uniforme conocida en la resolución actual. No compensa deformaciones de perspectiva.

### Límites interiores

Con dos capas, `interiores` estima la varianza de los canales RGB en una ventana de hasta 101 × 101 píxeles. El contraste local se pondera por esa desviación y por la distribución espacial del color. El ajuste alterna filas y columnas con costes enteros en unidades de 1/512. Cada recorrido resuelve la cadena con las etiquetas perpendiculares fijas. El óptimo de cada cadena no garantiza el óptimo del conjunto. El filtro de componentes favorece una figura principal y puede omitir fragmentos finos. Si el marco es completamente uniforme se conserva la ruta de Detalle.

Tras ese primer ajuste, una segunda pasada usa la [presión de expansión de los contornos activos de Cohen](https://www.ceremade.dauphine.fr/~cohen/mypapers/cohenCVGIP91.pdf) como punto de partida. La fuerza depende de la ocupación local y del tamaño de la figura. Se limita en objetos pequeños para evitar que se ensanchen los filamentos.

Con tres o más capas, el método parte de Detalle con un máximo de cinco veces el número solicitado, hasta 64. Reduce la partición usando el coeficiente de Bhattacharyya entre histogramas y el contraste de los contactos. Los fragmentos separados pueden reunirse si su afinidad alcanza 0,65. Cada contacto se examina a distancias de 1, 4 y 9 píxeles, descontando la variación a cada lado. La unión actualiza los pesos de las regiones vecinas. El ajuste final combina medias y varianzas locales con una penalización de Potts de ocho vecinos. Se excluye el píxel examinado de las estadísticas. Cada cambio adopta una etiqueta vecina horizontal o vertical. La transparencia activa Detalle en ambos modos.

La comparación a varias escalas se inspira en el [trabajo de Arbeláez y colaboradores](https://people.eecs.berkeley.edu/~malik/papers/arbelaezMFM-pami2010.pdf). La [fusión jerárquica de scikit-image](https://scikit-image.org/docs/stable/auto_examples/segmentation/plot_boundary_merge.html) y [SEEDS de OpenCV](https://docs.opencv.org/4.x/df/d81/classcv_1_1ximgproc_1_1SuperpixelSEEDS.html) sirvieron de referencias para separar la agrupación del ajuste final. Los pesos y la implementación en Rust son propios de Recrear.

El editor conserva el borrador hasta que el usuario aplica la propuesta, siguiendo el ciclo de revisión de máscaras de [GIMP](https://docs.gimp.org/3.2/en/gimp-tool-foreground-select.html) y [Krita](https://docs.krita.org/en/reference_manual/tools/colorize_mask.html). La corrección entre dos recortes propaga las marcas por caminos de coste mínimo hasta agotar un presupuesto de cinco unidades por píxel de alcance. Los saltos de color y opacidad encarecen el recorrido. La última marca en la misma posición prevalece. A igual coste entre marcas distintas, se prioriza la exclusión. El ajuste variacional mantiene fijos tanto los trazos como el exterior de la zona alcanzada.

La recomposición exacta solo comprueba que se conservan los colores y la cobertura. La calidad del límite se mide aparte con una máscara de referencia independiente.

### Ciclo de mejora de límites

Desde la raíz de `fuente`, el bucle procesa una lista de binarios locales de confianza. Cada ejecución deja intacta la versión base. Se necesitan Python 3.10 o posterior, NumPy, SciPy y Pillow en el entorno de pruebas. Las dos ediciones de la aplicación se pueden usar sin Python.

```powershell
& .\salida\venv\Scripts\python.exe .\herramientas\bucle_limites.py --base .\salida\Recrear-local\Recrear-Capas-dev7.exe --candidatos .\salida\Recrear-local\Recrear-Capas-dev8.exe --trabajos 4
```

1. Pasa las rutas de una o varias compilaciones después de `--candidatos`. La primera fase utiliza 10 fotos DIS5K VD y 100 BSDS500 val. Se omiten binarios repetidos. Para comparar de nuevo sobre el mismo conjunto se puede añadir `--mismo-conjunto-que ruta/al/resumen.json`.
2. Se mide el F1 de aristas horizontales y verticales con tolerancia cero. Primero se promedian las referencias de cada foto y después las fotos de cada conjunto. Se usa una partición de 2 capas para DIS5K y hasta 8 para BSDS500. Este criterio propio difiere de la evaluación oficial de BSDS500. Cada foto conserva el mismo peso aunque tenga más anotaciones.
3. Para pasar de fase se debe mejorar la media en al menos un conjunto y mejorar la media o conservar todas las particiones idénticas en el otro. Una pérdida de 5 puntos o más en una foto impide la recomendación. Es una regla de revisión de este proyecto. El criterio del 98 % se registra por separado. Se elige la mayor ganancia media dando igual peso a los dos conjuntos. Ante empate en cabeza se conserva la base.
4. Añade `--evaluar` una vez fijadas las variantes para evaluar solo la ganadora en las 22 fotos DIS5K TE4 y las 200 BSDS500 test. Los resultados de esta fase no intervienen en la selección. Las imágenes de evaluación reutilizadas sirven para comparar versiones. Para una nueva prueba ciega hacen falta fotos independientes.
5. Consulta `lote.json` y los archivos `resumen.json`, `fotos.csv` y `retrocesos.csv` en `salida/validar-limites/ciclo` o en la carpeta indicada por `--salida`. La salida 0 recomienda evaluar o revisar, 2 conserva la base y 1 indica un fallo del lote. El bucle termina al procesar las candidatas. No instala versiones, entrena modelos ni deja servicios activos.

Los bancos locales se leen desde `salida/validar-limites/banco-alta/{images,masks}` y `salida/validar-limites/berkeley/{val,test}`. El comparador exige imágenes y máscaras del mismo tamaño, confirma los conteos de aristas y comprueba la cobertura y la recomposición. La caché se identifica por el contenido del ejecutable, el método, el número de capas, la foto y su anotación. Para repetir una comparación sin caché, usa `herramientas/ciclo_limites.py --sin-cache`. Los diagnósticos parciales con `--rapido` o `--limite` se restringen al ajuste.

Las pruebas interactivas simulan clics con las máscaras VD y se ejecutan por separado. Sus métricas son asistidas. La primera simulación coloca cinco clics en el centro de errores grandes y la segunda coloca cinco pares a ambos lados de límites omitidos, con alcance de 32 píxeles.

```powershell
cargo test --release --locked --manifest-path codigo/app/Cargo.toml -p recrear-app --lib capas::revision:: -- --ignored --nocapture --test-threads=1
```

### Cálculo variacional

Se optimiza una energía de Potts en una banda de cuatro muestras a ambos lados de los límites de Detalle. La probabilidad local usa una [distribución t multivariante](https://docs.scipy.org/doc/scipy/reference/generated/scipy.stats.multivariate_t.html) con cuatro grados de libertad, una matriz de escala regularizada y factorización de Cholesky. Se excluye el píxel en decisión de la ventana de 11 × 11. El peso entre vecinos utiliza el tensor de estructura del color en [CIELAB](https://www.cie.co.at/publications/colorimetry-part-4-cie-1976-lab-colour-space-1) suponiendo muestras sRGB con blanco D65.

Los costes se cuantizan con siete bits fraccionarios. Cada [subproblema binario submodular](https://www.cs.cornell.edu/~rdz/Papers/KZ-PAMI04.pdf) se resuelve por corte mínimo. Para varias etiquetas se aplican movimientos de [expansión alfa](https://www.cs.cornell.edu/rdz/Papers/BVZ-pami01-final.pdf). Se mantienen fijas las marcas de las guías y los píxeles parcialmente transparentes. Las componentes de más de 120.000 nodos se procesan en bloques desplazados. Solo se aceptan descensos estrictos hasta que se estabilizan los movimientos permitidos. El óptimo de cada corte se refiere a su coste discreto. El modelo multietiqueta y la división por bloques pueden llegar a un mínimo local. Los parámetros son decisiones de implementación pendientes de validación con referencias independientes.
