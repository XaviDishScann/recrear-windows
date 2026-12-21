# Fidelidad de la edición de texto

## Dibujo de glifos con la tipografía conocida

Dos series de 192 sustituciones sobre papel blanco. En cada una se cruzan ocho familias, dos pesos, cuatro cuerpos y tres cambios. La segunda usa familias, tamaños y pares de texto distintos. Pillow con RAQM dibuja las referencias. La prueba entrega al motor la fuente, el color, el tamaño, la posición y el texto leídos. Así se aísla el dibujo de los errores de OCR y de reconstrucción del fondo. El motor estima el ajuste a la cuadrícula únicamente con la imagen anterior. La prueba abre la referencia posterior después de pintar las dos versiones.

| Serie | Error RGB sin ajuste | Con ajuste | Casos que mejoran | Empatan | Empeoran | Superan el doble umbral antes → después |
|---|---:|---:|---:|---:|---:|---:|
| [Desarrollo](glifos-desarrollo.json) | 9 083 187 | 4 373 075 | 165 | 27 | 0 | 92 → 140 |
| [Reserva](glifos-reserva.json) | 8 476 481 | 4 845 504 | 136 | 54 | 2 | 95 → 134 |

El error es la suma de diferencias absolutas de los canales RGB frente al dibujo ideal. Todos los píxeles son opacos. El doble umbral exige reducir a la mitad el error de dejar la imagen intacta, tanto en toda la imagen como en los píxeles donde la referencia cambia al menos 16 niveles en algún canal. En la reserva el error total frente al control bajó un 42,84 %. **Ninguna de las 384 salidas fue exacta píxel a píxel.** Las dos regresiones se conservan en el registro. En Oswald 400 de 12 px, caso 5, el error pasó de 27 757 a 28 466. En Work Sans 700 de 14 px, caso 115, pasó de 29 670 a 30 415.

Se probaron desplazamientos horizontales durante el desarrollo. Daban 4 463 717 de error y dos regresiones. Conservar el origen y acumular avances en unidades de 1/64 de píxel dio un error menor en esa serie. Después se ejecutó la reserva con el algoritmo fijado.

La opción se limita a líneas de documento pequeñas, de alto contraste, de un solo tramo y sin transformaciones, a escala 1×. Se exige una similitud coseno con la tinta observada superior a 0,91 y una reducción de la distancia superior al 26 % respecto al contorno libre. Los demás casos siguen dibujándose con sus contornos. El texto del SVG permanece editable. Una prueba compara el SVG completo con y sin perfil y comprueba la igualdad del renderizado a 2×. Se puede omitir la calibración definiendo `RECREAR_SIN_AJUSTE_RASTER=1` antes de abrir la sesión.

## Edición completa desde una imagen

Se usan las cuatro hojas de [estrés de documentos](../../benchmarks-texto/fase2/estres-documentos/README.md) y cuatro adicionales con el mismo diseño y otras fuentes principales, importes, cuerpos y degradaciones. Cada hoja contiene 20 celdas puntuadas y un cambio de texto. El motor recibe el archivo y el par de textos sin la familia ni las coordenadas.

| Hoja adicional | Familia | Cuerpo | Compresión | Ruido σ | Cambio |
|---|---|---:|---|---:|---|
| libre | Roboto | 16 | PNG | 0 | 269.41 → 306.28 |
| corto | Noto Serif | 12 | JPEG 82 | 3 | 157,23 → 157,88 |
| tenue | Ubuntu | 15 | JPEG 63 | 6 | 926.37 → 732.41 |
| fino | Open Sans | 11 | JPEG 39 | 11 | 01.237,18 → 75.960,43 |

La edición válida requiere el doble umbral dentro de la celda y en sus píxeles objetivo, un cambio visible, la sustitución literal en una única caja correcta y cero cambios de 16 niveles o más fuera de la celda. La igualdad 1 a 1 se mide por separado en la imagen completa, incluyendo diferencias de un solo nivel.

El [control](tablas-control.json) usa el motor de `7fc873b` sin MI-GAN. Incluye una captura diagnóstica del fondo antes de volver a pintar el texto. La [versión integrada sin MI-GAN](tablas-sin.json) usa la misma configuración y permite comparar ambas versiones. La [integrada con MI-GAN disponible](tablas-red.json) representa la configuración normal. Estos cambios incluyen la nueva lectura de columnas y el ajuste de los glifos.

| Serie | Textos exactos antes → después | Familias antes → después | Sustituciones literales antes → después | Ediciones válidas antes → después sin red | Válidas con red |
|---|---:|---:|---:|---:|---:|
| Original | 60 → 77/80 | 41 → 63/80 | 3 → 4/4 | 0 → 3/4 | 3/4 |
| Adicional | 64 → 68/80 | 15 → 52/80 | 4 → 3/4 | 1 → 2/4 | 2/4 |

Reducción del error RGB respecto a dejar el archivo intacto. Los valores negativos significan que la celda quedó más lejos de la referencia aunque se cambiara el texto. Se muestran también los píxeles alterados fuera de la celda desde un solo nivel.

| Hoja | Control sin red | Integrada sin red | Integrada con red | Píxeles objetivo con red | Exteriores con red | Válida con red |
|---|---:|---:|---:|---:|---:|---|
| tabla | 34,79 % | 62,19 % | 58,58 % | 70,29 % | 0 | Sí |
| rejilla | 39,73 % | 70,43 % | 67,76 % | 84,30 % | 0 | Sí |
| sombra | 39,12 % | 63,27 % | 61,61 % | 72,84 % | 0 | Sí |
| mixta | 27,94 % | 44,42 % | 40,79 % | 59,34 % | 0 | No |
| libre | 71,51 % | 88,97 % | 79,89 % | 86,40 % | 0 | Sí |
| corto | -152,12 % | -40,49 % | -33,26 % | 67,36 % | 0 | No |
| tenue | 38,39 % | 69,02 % | 66,24 % | 78,33 % | 0 | Sí |
| fino | -56,79 % | 26,89 % | 33,82 % | 57,29 % | 75 | No |

Las 160 celdas se localizaron en las tres ejecuciones. Con idéntico ajuste de relleno, el error RGB acumulado dentro de las celdas pasó de 451 712 a 245 983, una reducción del 45,54 %. Con la red disponible fue de 259 574. En los dos modos de la versión integrada pasaron el umbral de edición 5/8 páginas, frente a 1/8 en el control. **Ninguna edición alcanzó igualdad de píxeles.** Ocho cambios en tablas sintéticas no permiten estimar una tasa para otros documentos.

La mejora en la hoja mixta recupera el importe y elimina los cambios exteriores. El texto anterior de fino sufrió una regresión de lectura, de `01.237,18` a `01.237.18`. El buscador aceptó el cambio a `75.960,43`, pero la prueba lo rechaza. Con la red, de los 75 píxeles exteriores afectados, 23 difieren en al menos 16 niveles. En corto la sustitución es literal y mejora los píxeles objetivo, pero el redibujado en el resto de la celda empeora su error conjunto respecto a la imagen intacta.

Se utilizó `prueba_edicion` en modo release. En libre y corto se enlazó el mismo código de prueba con la biblioteca de la revisión compilada por Cargo, mediante `rustc`. En las otras seis se usó el binario enlazado directamente por Cargo. En mixta se comprobaron ambos enlaces y en sombra se repitió el de Cargo. Las repeticiones produjeron PNG idénticos y los mismos datos de lectura y de edición, excluidos los tiempos. Hubo interrupciones por presión de memoria al ejecutar pruebas en paralelo. El registro incluye las ocho hojas completas por modalidad.

## Cómo repetirlo

Se usó Linux x86-64 con Rust 1.100.1, tract 0.22.7, Tesseract 5.5.0 en español e inglés, Python 3.12, NumPy 2.3.5, Pillow 13.0.0 y RAQM. El catálogo de 215 familias y los modelos proceden de `prueba/preparar_texto.py`. La sesión completa incorpora además [238 familias del sistema](familias-del-sistema.txt), entre ellas Liberation Sans, para un total de 453. El [ensayo aislado del lector](../lectura/README.md) emplea únicamente las 215 familias y mide antes de crear las cajas de edición. La familia elegida puede variar entre esas pruebas y en otros equipos.

Desde la raíz del repositorio, con los recursos en `DATOS` y la carpeta temporal vacía. Para la prueba de glifos se pueden comparar las sumas recalculadas con las de los archivos publicados.

```bash
D=pruebas/precision-adaptativa/edicion
T=$(mktemp -d)
export RECREAR_FUENTES="$PWD/DATOS/fuentes" RECREAR_MODELOS="$PWD/DATOS/modelos"
export RECREAR_CPU_BASICA=1 OMP_THREAD_LIMIT=1 RAYON_NUM_THREADS=1
unset RECREAR_SIN_AJUSTE_RASTER RECREAR_SIN_COLUMNAS_CIFRAS RECREAR_SIN_RELLENO_NN
python3 -I "$D/glifos.py" "$RECREAR_FUENTES" "$T/A"
python3 -I "$D/glifos.py" "$RECREAR_FUENTES" "$T/B" --reserva
for dir in "$T/A" "$T/B"; do
    RECREAR_PANEL_GLIFOS="$dir" cargo test -j1 --manifest-path codigo/texto/Cargo.toml \
        --lib --release --locked editable::cuadricula -- --include-ignored --test-threads=1
done
python3 -I "$D/verificar.py" "$T/A/datos.json" "$T/B/datos.json" "$D"/glifos-*.json
```

La generación de tablas es determinista. El medidor anterior se mantiene intacto y comprueba las huellas SHA-256 de las referencias antes de comparar los píxeles de salida. Cada variante usa una carpeta nueva porque `prueba_edicion` omite los resultados existentes.

```bash
python3 -I "$D/reserva.py" "$RECREAR_FUENTES" "$T/adicionales" --original "$T/originales"
export RECREAR_VARIANTES='sin=RECREAR_SIN_RELLENO_NN;red='
for hojas in originales adicionales; do
    cargo run -j1 --manifest-path codigo/texto/Cargo.toml --release --locked --bin prueba_edicion -- \
        "$RECREAR_FUENTES" DATOS/tessdata "$T/$hojas" "$T/salidas"
done
for variante in sin red; do
    python3 -I "$D/reserva.py" "$RECREAR_FUENTES" "$T/adicionales" \
        "$T/salidas/$variante" --original "$T/originales" > "$T/$variante.json"
done
```

Para repetir el control, ejecutar el binario compilado desde `7fc873b` con `RECREAR_SIN_RELLENO_NN=1` y sin definir `RECREAR_VARIANTES`, sobre las mismas dos carpetas de entrada y con otra carpeta de salida. Puntuar esa salida con la misma llamada a `reserva.py`. Para aislar la calibración en una sesión hay que abrirla de nuevo en otro proceso. Las dos variantes del ejemplo comparten la lectura y cambian únicamente el relleno.

### Cara local con permiso de uso

El ensayo admite un archivo local como argumento en lugar del catálogo. Se prueba su cara predeterminada tal como viene en el archivo. El identificador «Cara local» y el valor 400 son claves internas del ensayo. Este modo no estima peso ni nombre. El archivo se lee en memoria, no se incrusta y no se envía. Las imágenes de prueba permanecen en la carpeta temporal y contienen los textos elegidos. El ensayo rechaza los casos en los que falten glifos y los que rebasen el lienzo de 190 × 48. El resultado verifica esos textos, esa cara y esos tamaños.

```bash
cara=/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf
python3 -I "$D/glifos.py" "$cara" "$T/local" \
    --cambio 'Δείγμα' 'Σχήμα' --cambio 'Пример' 'Проект' --cambio 'رقم ١٢' 'رقم ٣٤'
RECREAR_FUENTES="$cara" RECREAR_PANEL_GLIFOS="$T/local" \
    cargo test -j1 --manifest-path codigo/texto/Cargo.toml --lib --release --locked \
    editable::cuadricula -- --include-ignored --test-threads=1
python3 -I "$D/verificar.py" --local "$T/local/datos.json"
```

En [DejaVu Sans TTF](local-ttf.json) mejoraron los ocho cambios en griego y cirílico. El árabe mantuvo el dibujo vectorial en sus cuatro casos. En [Inter Regular OTF](local-otf.json), con el archivo de `codigo/app/fuentes` y sin especificar `--cambio`, mejoraron 12/12. Ninguno alcanzó igualdad de píxeles. Un control con Inter y el par «名» → «字» fue rechazado por ausencia de glifos. No se probó una fuente comercial de pago.
