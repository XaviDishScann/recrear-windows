# Prueba abierta de tipografía local

La prueba mide si Recrear reconoce una fuente a partir de una línea recortada cuya transcripción ya conoce. Cada imagen pasa dos veces por el buscador local. En la primera búsqueda se comprueba la familia y el estilo. En la segunda se retiran todos los pesos, cursivas y copias con el mismo nombre de familia antes de repetir la búsqueda. Esta segunda pasada mide con qué frecuencia una alternativa parecida podría confundirse con la original.

Se admiten fuentes instaladas por el sistema o por el usuario, carpetas con archivos TTF, OTF o colecciones TTC y el catálogo local de Recrear. Las comerciales se prueban en el equipo que dispone de ellas. La herramienta analiza las fuentes y los recortes dentro del equipo. El directorio de muestra contiene recortes, textos y nombres de fuentes. Debe quedar fuera de Git. Los informes solo contienen identificadores numéricos, escritura, peso, cursiva, posiciones de la familia y valores de ajuste. Los nombres de familias y rutas se omiten.

## Cómo reproducirlo en Windows

Se necesita Rust, el entorno de compilación del proyecto, Python con Pillow y RAQM, fontTools y, para el catálogo WOFF2, Brotli. Los ejemplos parten de la raíz del repositorio. Se crea una carpeta temporal por ejecución para evitar mezclar resultados.

```powershell
$dir = Join-Path $env:TEMP ("recrear-" + [guid]::NewGuid())
$carpeta = "D:\FuentesAutorizadas"
$opciones = @("--sistema", "--carpeta", $carpeta, "--catalogo", $env:RECREAR_FUENTES)
python -I pruebas/benchmarks-texto/abierto/generar.py $dir @opciones --por-escritura 4
cargo run --release --manifest-path codigo/texto/Cargo.toml --bin prueba_abierta -- $dir "$dir.json" @opciones
python -I pruebas/benchmarks-texto/abierto/verificar.py "$dir.json"
```

Para utilizar solo las fuentes instaladas, se puede definir `$opciones = @("--sistema")`. Las carpetas adicionales se indican repitiendo `--carpeta`. En Windows se inspeccionan las carpetas de fuentes de Windows y del usuario. La exploración del catálogo utiliza los subconjuntos latino y latino extendido que carga la aplicación. Los demás alfabetos requieren familias locales que contengan esos glifos.

El generador dibuja con FreeType y RAQM de Pillow, de forma independiente del ajuste de Recrear. El tamaño predeterminado es de 32 px. `--tam` lo modifica. `--escritura Latn --escritura Grek` limita la muestra a las escrituras indicadas y `--por-escritura 0` incluye todas las caras compatibles. El muestreo tiene semilla fija y alterna pesos, cursivas y familias. El programa indica qué escrituras carecen de cobertura. Se ensaya la instancia predeterminada de las fuentes variables.

Para evaluar imágenes propias, se admite una carpeta con un `muestra.json` y un recorte de una línea por registro, preferiblemente sobre fondo uniforme. Cada imagen debe estar dentro de la carpeta y utilizarse una sola vez.

```json
[
  {"archivo":"000000.png", "texto":"Edición y diseño", "familia":"Arimo", "peso":400, "cursiva":false, "escritura":"Latn"}
]
```

## Métricas

El buscador filtra familias que no cubren el texto. Ejecuta `ocr::fit` con la transcripción fija y `afinar::elegir_en` para comparar el dibujo. El nombre de referencia, peso y cursiva nunca se proporcionan a esas funciones.

| Recuento | Criterio |
|---|---|
| Con fuente | La familia, peso y cursiva de referencia están cargados y cubren el texto. El informe indica cuántos registros cumplen la condición. |
| Top 1 | El primer nombre coincide con el de referencia, ignorando mayúsculas y espacios exteriores. |
| Top 5 | La referencia figura entre el ganador y hasta cuatro familias distintas sugeridas por la preselección de la línea. Puede haber menos de cinco. |
| Estilo exacto | Se aciertan a la vez la familia ganadora, el peso y la cursiva. |
| Sin fuente | Se retira la familia de referencia y se repite el cálculo desde cero en todos los casos. Se informa por separado cuántos conservan alternativas compatibles. |
| Falso positivo | El ajuste de una candidata sin la familia disponible pasa el umbral experimental. Una sugerencia no implica que se haya confirmado su identidad. |

El umbral experimental fijado antes de medir es `Afinado.rel ≤ 0,04`. Se calcula con el error cuadrático entre la tinta y el dibujo, dividido por la suma de sus energías. Cuando no se puede medir, se rechaza. El informe muestra también cuántas identificaciones correctas con la fuente disponible sobreviven al umbral. Es un criterio de laboratorio, sin calibración como probabilidad y sin efecto en la app.

Cada informe de resultados permite verificar cada total con `verificar.py`. Para una validación independiente con otros documentos hay que repetir el ensayo desde los recortes originales. La métrica no cubre la transcripción OCR, la detección de líneas, la edición ni el servicio comercial. La base forzaba la dirección de izquierda a derecha. Más abajo se mide la corrección de la composición bidireccional. Un mismo patrón de píxeles puede representar familias distintas, especialmente dentro de colecciones regionales. La comparación de nombres sigue siendo estricta.

## Línea base del 21 de diciembre de 2026

Se ejecutó en Linux x86_64 con Rust 1.100.1, Python 3.12.16, Pillow 13.0.0, FreeType 2.14.3, RAQM 0.11.0, fontTools 4.61.1 y Brotli 1.2.1. La sonda se enlazó con las bibliotecas del motor de la revisión `0901855` (tract 0.21.21). Esta prueba no utiliza redes neuronales. Se utilizó la escala predeterminada de 32 px y cuatro muestras por escritura. Las fuentes fueron las disponibles localmente. No se midió ninguna colección comercial privada. El número de familias instaladas, las versiones y los glifos cubiertos pueden cambiar los resultados en otro equipo.

### Colecciones chinas, japonesas y coreanas

[Resultados CJK por caso y por estilo](cjk.json). Se usó `--carpeta /usr/share/fonts/opentype/noto` en ambos programas y `--escritura Hani --escritura Hang --escritura Kana` al generar la muestra. Las cuatro colecciones TTC aportaron 30 caras de 15 familias. Había 14 alternativas en cada búsqueda negativa.

| Escritura | Familia top 1 | Familia top 5 | Familia y estilo | Falsos positivos sin la familia |
|---|---:|---:|---:|---:|
| Hangul | 1/4 | 2/4 | 1/4 | 4/4 |
| Han | 3/4 | 4/4 | 3/4 | 4/4 |
| Kana | 1/4 | 2/4 | 1/4 | 4/4 |
| **Total** | **5/12** | **8/12** | **5/12** | **12/12** |

Solo hubo nueve PNG distintos para los doce nombres y estilos ensayados. Las parejas de registros 0 y 3, 5 y 7, y 8 y 10 produjeron archivos idénticos byte por byte, con nombres de familia distintos. Diez de las doce búsquedas mantuvieron exactamente el mismo error al retirar la familia verdadera. En esta muestra, el umbral experimental aceptó todas las alternativas. La semejanza visual por sí sola resulta insuficiente para confirmar la identidad de la fuente en estos casos.

### Diecinueve escrituras con TTF, OTF y catálogo

[Resultados por caso, escritura y estilo](multilingue.json). Se compararon 76 recortes únicos frente a 419 familias. La búsqueda descartó las familias sin cobertura para la frase evaluada. En 52 casos quedaron menos de cinco familias posibles, incluida la correcta. Esta restricción facilita el top 5. La columna de aceptaciones correctas divide los aciertos de familia con error de hasta 0,04 entre todas las consultas positivas, incluidas las rechazadas.

| Estilo | Familia top 1 | Familia top 5 | Familia y estilo | Aceptaciones correctas | Falsos positivos sin la familia |
|---|---:|---:|---:|---:|---:|
| 400-cursiva | 6/6 | 6/6 | 6/6 | 5/6 | 1/6 |
| 400-recta | 29/32 | 32/32 | 29/32 | 26/32 | 0/32 |
| 700-cursiva | 6/6 | 6/6 | 5/6 | 5/6 | 0/6 |
| 700-recta | 30/32 | 32/32 | 30/32 | 29/32 | 0/32 |
| **Total** | 71/76 | 76/76 | 70/76 | 65/76 | 1/76 |

Los cinco errores de familia se concentraron en árabe (1 de 4 aciertos) y hebreo (2 de 4). En las otras 17 escrituras la primera sugerencia acertó las cuatro líneas por escritura. Esta muestra es pequeña, utiliza una sola frase por escritura y no mide el comportamiento ante escaneos o fotografías.

Se indicó la misma selección de fuentes al generador y al binario de prueba. Este ejemplo para Bash presupone que el catálogo indicado por `RECREAR_FUENTES` y las carpetas existen. La salida se deja fuera del árbol de Git.

```bash
dir=$(mktemp -d)
opciones=(--carpeta /usr/share/fonts/truetype/dejavu --carpeta /usr/share/fonts/truetype/noto --carpeta /usr/share/fonts/opentype/urw-base35 --catalogo "$RECREAR_FUENTES")
python3 -I pruebas/benchmarks-texto/abierto/generar.py "$dir/muestra" "${opciones[@]}"
cargo run --release --manifest-path codigo/texto/Cargo.toml --bin prueba_abierta -- "$dir/muestra" "$dir/multilingue.json" "${opciones[@]}"
```

### Detección automática de fuentes del sistema

[Prueba de integración de las carpetas del sistema](sistema.json). Con `--sistema` y el generador limitado a `--escritura Latn`, la sonda encontró 267 familias en Linux. Esta comprobación cubre cuatro líneas, sin catálogo adicional.

| Muestra | Familia top 1 | Familia top 5 | Familia y estilo | Aceptaciones correctas | Falsos positivos sin la familia |
|---|---:|---:|---:|---:|---:|
| Latina | 4/4 | 4/4 | 4/4 | 4/4 | 1/4 |

## Composición bidireccional

Al mantener el texto en orden lógico, HarfRust puede unir las letras árabes y situar sus marcas. La dirección de cada tramo y su orden de lectura visual se calculan con Unicode BiDi. La medición aisló los cambios de [fuentes.rs](../../../codigo/texto/src/fuentes.rs) y sus módulos sobre el motor base. Las dos versiones del buscador recibieron los mismos PNG y transcripciones, con 419 nombres de familia distintos en el catálogo. Se comprobó que, en las 68 líneas de la serie inicial ajenas al árabe y al hebreo, todos los campos de cada observación coinciden antes y después.

| Serie y resultados por caso | Familia top 1 | Familia, peso y cursiva | Aceptaciones correctas | Falsos positivos sin la familia |
|---|---:|---:|---:|---:|
| 19 escrituras, 32 px · [base](multilingue.json) y [actual](multilingue-bidi.json) | 71 → 76/76 | 70 → 76/76 | 65 → 73/76 | 1 → 1/76 |
| Reserva con marcas, 27 px · [base](reserva-base.json) y [actual](reserva-bidi.json) | 5 → 12/12 | 5 → 12/12 | 4 → 11/12 | 0 → 0/12 |
| Reserva con números, 39 px · [base](numeros-base.json) y [actual](numeros-bidi.json) | 8 → 12/12 | 6 → 12/12 | 4 → 12/12 | 1 → 1/12 |

La reserva cambia las frases y el tamaño. Cada serie reúne cuatro líneas de cada una de tres escrituras, árabe, hebrea y latina. Se pueden repetir las mismas caras entre series. Los 24 aciertos de estilo de la reserva miden transcripciones conocidas. En cuatro consultas negativas de la serie con números, al retirar la familia correcta no quedaba ninguna alternativa con cobertura suficiente.

### Repetir la prueba y validar el cursor de forma independiente

Desde la raíz, en Bash, se reutilizan `dir` y `opciones` del ejemplo de 19 escrituras. El segundo bloque requiere HarfBuzz nativo y DejaVu Sans. La [prueba del cursor](../../../codigo/estudio/tests/direccion.rs) está marcada para ejecución explícita porque necesita el archivo de la fuente y la tabla local de referencia.

```bash
abierto=pruebas/benchmarks-texto/abierto
motor=(cargo run --release --locked --manifest-path codigo/texto/Cargo.toml --bin prueba_abierta --)
for serie in reserva numeros; do
    tam=27
    if [ "$serie" = numeros ]; then tam=39; fi
    python3 -I "$abierto/generar.py" "$dir/$serie" --serie "$serie" --tam "$tam" "${opciones[@]}"
    "${motor[@]}" "$dir/$serie" "$dir/$serie.json" "${opciones[@]}"
done

export RECREAR_FUENTE_BIDI=/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf
export RECREAR_REFERENCIA_BIDI="$dir/referencia.tsv"
python3 -I "$abierto/referencia_harfbuzz.py" "$RECREAR_FUENTE_BIDI" "$RECREAR_REFERENCIA_BIDI"
cargo test --release --locked --manifest-path codigo/estudio/Cargo.toml --test direccion -- --include-ignored --nocapture
```

Con HarfBuzz 10.2.0 se verificaron **82 de 82 glifos** de siete líneas, incluidos sus identificadores, índices de grupos y coordenadas en unidades de fuente con tolerancia inferior a 0,01. La [referencia](referencia_harfbuzz.py) lee el archivo con la biblioteca nativa y utiliza índices UTF-32. A partir de sus avances se calcularon **456 puntos de clic** con tres ángulos (−14°, 0° y 11°), dos separaciones adicionales de palabras (0 y 6 px) y escala horizontal del 85 %. Los 456 dieron el índice esperado y devolvieron el cursor a menos de 0,001 px del punto previsto.

Una prueba adicional combina `ABC אב 42` con interletraje de 1,5 px y 7 px extra entre palabras. Comprueba el orden visual, los diez huecos del cursor y la distinción entre tramos continuos y discontinuos. La primera ejecución con la biblioteca anterior al cambio de afinidad falló al comprobar esas posiciones. Tras recompilar [la resolución de fronteras](../../../codigo/texto/src/fuentes/direccion.rs), pasaron las dos pruebas de dirección y las dos [pruebas de escala](../../../codigo/estudio/tests/escala.rs). Se conservaron los 2.268 aciertos de clic y las 90 escenas de ancho sin diferencias en 5.443.200 píxeles. La ejecución local enlazó las pruebas con las bibliotecas compiladas mediante Rust, fuera del flujo de Windows.

## Qué letras ayudan a distinguir las variantes CJK

El [sondeo](sondeo.json) recibió las 30 caras de las colecciones Noto, sin recortes ni etiquetas de referencia. El [selector](../../../codigo/texto/src/fuentes/desempate.rs) dibujó 75 grupos que todas las caras cubrían. Compara máscaras centradas a 23 y 43 px y considera distinguible un par si la suma de diferencias absolutas dividida por la suma de ambas máscaras alcanza 0,06 en ambos tamaños. Eligió `遍 .,` para separar 435 de 435 pares en esas condiciones. Al buscar en recortes nuevos, el texto corto por sí solo resultó insuficiente.

| Recorte | Familia y estilo | Familia top 5 | Aceptaciones correctas | Falsos positivos sin la familia |
|---|---:|---:|---:|---:|
| [Frase inicial, 32 px](cjk.json) | 5/12 | 8/12 | 5/12 | 12/12 |
| [Solo los caracteres propuestos, 37 px](cjk-c.json) | 6/12 | 12/12 | 6/12 | 9/12 |
| [Frase inicial con el anexo propuesto, 32 px](cjk-ac.json) | 12/12 | 12/12 | 12/12 | 4/12 |
| [Otra línea elegida a mano, 37 px](cjk-b.json) | 12/12 | 12/12 | 10/12 | 5/12 |

Se comprobó que las cuatro series conservan las mismas familias y estilos en el mismo orden. Cada caso evalúa una única línea. El anexo se compuso en una nueva imagen de prueba. Su utilidad en una imagen real depende de encontrar letras adicionales en el mismo estilo. La prueba del panel con dos recortes separados utiliza otro protocolo.

```bash
noto=(--carpeta /usr/share/fonts/opentype/noto)
escrituras=(--escritura Hani --escritura Hang --escritura Kana)
"${motor[@]}" --sondar "$dir/sondeo.json" "${noto[@]}"
anexo=$(python3 -c 'import json,sys;print(json.load(open(sys.argv[1],encoding="utf8"))["texto"])' "$dir/sondeo.json")
python3 -I "$abierto/generar.py" "$dir/cjk" "${noto[@]}" "${escrituras[@]}"
python3 -I "$abierto/generar.py" "$dir/cjk-ac" "${noto[@]}" "${escrituras[@]}" --anexo "$anexo"
python3 "$abierto/segunda.py" "$dir/cjk" "$dir/cjk-b" "${noto[@]}"
python3 "$abierto/segunda.py" "$dir/cjk" "$dir/cjk-c" "${noto[@]}" --frase "$anexo"
for serie in cjk cjk-b cjk-c cjk-ac; do
    "${motor[@]}" "$dir/$serie" "$dir/$serie.json" "${noto[@]}"
done
```

## Comprobar los informes

Desde esta carpeta se recalculan los recuentos de los once informes que contienen casos individuales. El archivo de sondeo solo resume las máscaras de las fuentes.

```bash
python -I verificar.py multilingue.json multilingue-bidi.json cjk.json cjk-b.json cjk-c.json cjk-ac.json sistema.json reserva-base.json reserva-bidi.json numeros-base.json numeros-bidi.json
python -I test_verificar.py
```
