# Lectura de importes, referencias y porcentajes

En una tabla con varias familias tipográficas, la familia mayoritaria de la página puede dar un resultado incorrecto en una columna entera. El nuevo paso agrupa renglones que comparten margen izquierdo, centro o margen derecho. Exige al menos tres líneas separadas de altura parecida y admite hasta 19 píxeles de alto de tinta. Compara el dibujo de las cifras contra los píxeles originales y conserva la lectura anterior si la evidencia es ambigua.

La decisión de familia y grosor utiliza hasta ocho líneas por columna y 120 votos por página. Si hay más de 512 familias, se acota la búsqueda a las de documento y las preseleccionadas por el lector. Las hipótesis de formato sirven para votar. El motor exige otra comprobación por línea para modificar signos, espacios o separadores decimales. No sustituye dígitos unidos. Puede quitar un dígito aislado inmediatamente antes de un porcentaje si el símbolo apareció en la mayoría de la columna, la similitud coseno supera 0,95 y la mejora y la distancia a la siguiente alternativa superan 0,20 y 0,10 respectivamente. El registro conserva el cambio y el editor verifica también el ajuste del contorno vectorial.

## Panel de desarrollo

Se usaron los cuatro documentos del [panel de estrés](../../benchmarks-texto/fase2/estres-documentos/README.md) para estudiar fallos. El panel contiene 80 celdas con texto de 11 a 14 px, ruido, compresión, gradientes, separadores y varias familias. Se mide la lectura inmediatamente después de ajustar las filas, antes de agrupar bloques editables o cambiar el contenido. Esta evaluación no mide la fidelidad visual de una edición.

| Hoja | Celdas localizadas antes y después | Texto literal antes → después | Familia literal antes → después |
|---|---:|---:|---:|
| Tabla | 20/20 | 18 → 20 | 18 → 20 |
| Rejilla | 20/20 | 15 → 20 | 10 → 19 |
| Sombra | 20/20 | 17 → 19 | 14 → 20 |
| Mixta | 20/20 | 12 → 19 | 2 → 20 |
| **Total** | **80/80** | **62 → 78 (97,50 %)** | **44 → 79 (98,75 %)** |

Persisten dos errores de lectura. En sombra se leyó `417,00` en lugar de `417.00`. En mixta se leyó `97,49 %` en lugar de `07.40 %`. En rejilla, la familia de `30,81` quedó en Fira Sans en lugar de Tinos. Para esa línea el contorno vectorial de la familia propuesta superaba el límite de error permitido.

## Reserva nueva

Antes de consultar sus resultados se seleccionaron los cuatro índices impares siguientes a la batería anterior de 48 páginas. Son 49, 51, 53 y 55, con fechas, coordenadas, horas y porcentajes, en Arimo, Tinos, Cousine y Carlito. Las dos pistas comparten las mismas 77 líneas numéricas. La reserva se evaluó con la implementación cerrada sobre el panel de desarrollo.

| Métrica sobre 77 líneas por pista | PNG antes → después | JPEG antes → después |
|---|---:|---:|
| Localización | 77 → 77 | 77 → 77 |
| Texto exacto | 66 → 67 | 66 → 68 |
| Familia exacta | 70 → 71 | 67 → 71 |
| Grosor exacto | 71 → 72 | 71 → 74 |
| Error de cuerpo inferior al 5 % | 69 → 70 | 67 → 70 |
| Error de cuerpo inferior al 10 % | 73 → 74 | 67 → 71 |
| Coincidencia conjunta | 65 → 66 (85,71 %) | 61 → 63 (81,82 %) |

Ninguna de las siete métricas perdió aciertos individuales en la reserva. En el conjunto de las dos codificaciones se pasó de 49 a 44 errores de carácter sobre 904 caracteres, excluidos los espacios. Sigue habiendo lecturas de cifras truncadas y duplicadas, especialmente en porcentajes. La mejora es menor que en el panel de desarrollo. Cuatro páginas sintéticas permiten detectar regresiones concretas. No acreditan la misma tasa para documentos reales, otros alfabetos ni fuentes comerciales.

## Reproducción y alcance

Se mantienen las reglas originales de [cifras](../../benchmarks-texto/fase2/CIFRAS.md) y del panel. El panel exige una sola lectura con el centro en la celda, texto literal con espacios y nombre de familia literal. La reserva reutiliza `cifras_comparar.py`, incluidas omisiones, validación de todas las páginas y normalización de espacios consecutivos. La coincidencia conjunta exige texto, familia, grosor, cursiva y cuerpo con error inferior al 5 % en la misma línea.

Las [capturas](capturas/) permiten volver a calcular los [resultados](resultados.json) sin repetir el reconocimiento. La referencia se genera con los scripts de fase 2 y se guarda separada del manifiesto de entrada. Desde la raíz del proyecto, con el catálogo de 215 familias de `prueba/preparar_texto.py`, Python 3.12, Pillow 13.0.0 con RAQM y NumPy 2.3.5 se puede comprobar lo guardado.

```bash
L=pruebas/precision-adaptativa/lectura
python3 -I "$L/preparar.py" DATOS/fuentes M
python3 -I "$L/test_medir.py"
python3 -I "$L/medir.py" M "$L/capturas" > recalculado.json
```

Para aislar el cambio se usó la misma pila de la prueba de cifras, con Linux x86-64, Tesseract 5.5.0, idiomas español e inglés, tract 0.21.21 del commit `0901855` y los módulos `doc.rs` y `doc/` de esta revisión. El ejecutable de prueba leyó los píxeles una vez y se guardaron las filas antes de la nueva etapa. Sobre esas mismas filas y la imagen original se ejecutó la función de producción con el catálogo completo y sin fuentes del sistema. Se guardaron los datos de medición de las predicciones, sin imágenes ni archivos tipográficos. La lectura y el ajuste previos usaron dos hilos Rayon y la etapa aislada, uno.

Se repitió el panel completo desde las imágenes con tract 0.22.7, un hilo Rayon y el mismo catálogo. Se capturaron las filas a ambos lados de la llamada dentro de `doc_fit`. Las 94 predicciones de texto y familia, incluidos los encabezados y pies, coincidieron fila a fila con las capturas en cada variante. La nueva etapa consumió 2.016, 2.644, 2.348 y 1.693 ms respectivamente, 8,701 s de 267,567 s totales en esa ejecución compartida. El tiempo se informa como referencia de coste en Linux. La reserva solo se ejecutó con la pila de la prueba de cifras.

Para contrastar el cambio con el binario de la revisión que se quiera verificar, ejecutar las dos variantes con los mismos modelos y un directorio de salida nuevo. El ejecutable reanuda los archivos existentes. En la salida estándar de `prueba_fontatlas` el rectángulo del detector no se publica, por lo que el evaluador calcula la caja a partir de la línea base con la convención de `boe_medir.py`. Se comprobó que ambos rectángulos asignan las mismas celdas en las 80 referencias del panel medido.

```bash
export RECREAR_MODELOS="$PWD/DATOS/modelos" OMP_THREAD_LIMIT=1 RAYON_NUM_THREADS=2
export RECREAR_COMO_APP=1 RECREAR_CPU_BASICA=1
unset RECREAR_SISTEMA RECREAR_SIN_AFINAR RECREAR_SIN_CORTO RECREAR_SIN_CUADRICULA
unset RECREAR_SIN_COLUMNAS_CIFRAS
mkdir SALIDA
for grupo in panel reserva; do
    RECREAR_SIN_COLUMNAS_CIFRAS=1 prueba_fontatlas DATOS/fuentes DATOS/tessdata "M/$grupo" "SALIDA/$grupo-antes.jsonl"
    prueba_fontatlas DATOS/fuentes DATOS/tessdata "M/$grupo" "SALIDA/$grupo-despues.jsonl"
done
python3 -I "$L/medir.py" M SALIDA
```
