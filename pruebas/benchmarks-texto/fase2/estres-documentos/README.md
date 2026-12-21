# Estrés de tablas pequeñas y edición localizada

Este panel mide el flujo desde la imagen hasta el resultado de editar **una única celda**. Las entradas son sintéticas con verdad conocida. Las cuatro hojas se fijaron antes de medir y no se emplearon para ajustar el motor. Son 80 celdas, 4 cambios de texto y cuatro condiciones distintas. Un solo caso por condición permite encontrar defectos, pero no estimar una tasa para cada tipo de documento.

| Hoja | Letra principal | Condición | Sustitución solicitada |
|---|---|---|---|
| tabla | Arimo 14 px | PNG, rejilla de 1 px | 31.08 → 64.57 |
| rejilla | Tinos 11 px | JPEG 70, ruido σ 3, líneas de 2 px | 180,25 → 307,61 |
| sombra | Lato 13 px | JPEG 54, ruido σ 7, iluminación irregular | 417.09 → 692.58 |
| mixta | Cousine 12 px | JPEG 46, ruido σ 9, bandas de color, dos familias adicionales | 2.184,06 → 5.731,49 |

Las cuatro hojas contienen cuatro columnas y cinco filas, referencias alfanuméricas, importes, porcentajes, una cabecera y una nota fuera de la tabla. El valor en la fila siguiente difiere del objetivo en una sola cifra. Los títulos y pies son distractores. No forman parte de las 80 celdas puntuadas. Las imágenes anteriores y posteriores se dibujan por separado con Pillow, usando el mismo fondo, ruido y compresión en cada par.

## Reglas congeladas

- **Lectura**. El centro de la caja predicha debe estar dentro de la celda. Texto y familia se puntúan por separado, con coincidencia literal y una sola caja por celda. La puntuación incluye las omisiones. Cambiar un punto por una coma es un error. Se mide el nombre de familia sin admitir sustitutos.
- **Localización y edición**. El control exige un único cambio aceptado, en la celda de referencia, con texto anterior y posterior exactos. El buscador de `prueba_edicion` puede aceptar coincidencias aproximadas. El evaluador las comprueba contra la verdad después de la edición.
- **Verificación visual**. La referencia ideal es la hoja original con la celda sustituida por el dibujo independiente de la versión nueva. El error es la suma absoluta de diferencias RGB. Se exige reducirlo al menos un 50 % tanto en la celda completa como en los píxeles donde el cambio ideal difiere del original en 16 niveles o más en algún canal. Debe cambiar al menos uno de esos píxeles y ninguno fuera de la celda puede variar 16 niveles o más. Este umbral permite diferencias pequeñas entre decodificadores de JPEG. También se informa cuántos píxeles exteriores difieren desde un nivel.
- **Edición 1:1**. Además de superar todos los controles anteriores, ningún píxel RGB puede diferir de la referencia ideal. La aceptación semántica de la sustitución no basta para acreditar precisión de rasterizado.

## Reproducción

Desde la raíz del proyecto, con `DATOS` preparado por `prueba/preparar_texto.py`, Python con Pillow, RAQM y NumPy y el binario de prueba del módulo de texto. Usar una salida vacía por ejecución, ya que el programa omite casos si ya tienen un JSON.

```bash
F=pruebas/benchmarks-texto/fase2/estres-documentos
python3 -I "$F/generar.py" DATOS/fuentes HOJAS
export RECREAR_MODELOS="$PWD/DATOS/modelos" RECREAR_CPU_BASICA=1
export OMP_THREAD_LIMIT=1 RAYON_NUM_THREADS=1
prueba_edicion DATOS/fuentes DATOS/tessdata HOJAS SALIDA
python3 -I "$F/medir.py" HOJAS SALIDA
python3 -I "$F/test_medir.py"
```

La aplicación recibe el texto que debe buscar y el sustituto, sin cajas ni familias de referencia. El archivo separado `verdad.json` identifica las celdas y las huellas de las imágenes de entrada y de referencia. Los controles del evaluador cubren el resultado ideal, una imagen intacta pese a declararse el cambio, una alteración en la celda vecina, daño exterior de un píxel, una caja falsa, un separador erróneo y una lectura duplicada.

## Medición del panel

Se ejecutó la sesión de edición de la primera versión de esta rama, previa al separador de celdas. Se usó Linux x86-64, Rust 1.100.1, tract 0.22.7, Tesseract 5.5.0, los idiomas español e inglés y las 215 familias de la aplicación. La generación utilizó Python 3.12, Pillow 13.0.0 y NumPy 2.3.5. [Resultados por caso](resultados.json).

| Hoja | Celdas localizadas | Texto exacto | Familia exacta | Sustitución exacta | Reducción del error en la celda | En los píxeles objetivo | Píxeles cambiados fuera desde 1 nivel |
|---|---:|---:|---:|---|---:|---:|---:|
| tabla | 20/20 | 17/20 | 18/20 | Sí | 31,05 % | 52,27 % | 0 |
| rejilla | 20/20 | 15/20 | 10/20 | Sí | 35,44 % | 57,58 % | 0 |
| sombra | 20/20 | 16/20 | 13/20 | Sí | 37,20 % | 49,02 % | 0 |
| mixta | 20/20 | 12/20 | 0/20 | No | 25,12 % | 46,87 % | 3 |

Se localizaron 80/80 celdas. Se reconocieron 60/80 textos y 41/80 familias. La sustitución literal en la celda solicitada funcionó en 3/4 documentos. Pasaron el criterio visual 0/4 y la igualdad píxel por píxel 0/4. El resultado muestra por qué verificar únicamente el texto introducido sobreestima la fidelidad de la edición.

En la hoja mixta el lector añadió un punto al final de `2.184,06`, que se conservó al sustituir el importe por `5.731,49`. El motor marcó la operación como aceptada. El evaluador la rechazó al comparar la puntuación y encontró tres píxeles alterados fuera de la celda, dos de ellos en al menos 16 niveles. Las otras tres hojas conservaron todos los píxeles exteriores. Los nueve controles del evaluador incluyen un cambio de un nivel fuera de la celda y un error de dimensiones.

### Repetición con el separador activo

Se recompiló `prueba_edicion` con Cargo en modo release y el archivo de dependencias bloqueado. Se procesaron las cuatro entradas desde cero en un directorio vacío. Los cuatro PNG de salida y el informe de `medir.py` coincidieron byte por byte con la primera ejecución. No hubo ganancia en estas hojas. El cambio de segmentación se mide por separado a continuación.

## Separación de valores unidos por el lector

El resultado anterior constituye el control previo. El nuevo separador trata el problema específico de dos o más importes confundidos con una única línea. Requiere grupos de cifras que ya estuviesen en la lectura, un divisor vertical suficientemente largo por cada separación y tinta independiente a ambos lados. Ante indicios contradictorios conserva la línea completa. Se verificaron tres controles en Rust que cubren decimales, símbolos de moneda, trazos cortos, divisores adicionales, texto corriente y celdas vacías.

La [comparación desde imagen](separacion.json) se limita a casos de **entrenamiento** de la [batería de cifras](../CIFRAS.md) elegidos a partir del defecto observado. Se enlazó el módulo de documento de esta rama contra la pila de referencia de dicha batería con tract 0.21.21. Las dos pasadas de cada imagen usan el mismo binario y los mismos recursos. La pasada anterior desactiva solo el separador con `RECREAR_SIN_SEPARAR_CELDAS=1`. La siguiente elimina esa variable. La medida conjunta exige texto, familia, peso, cursiva y cuerpo con error inferior al 5 %. Se mantienen los resultados originales de reserva.

| Imagen | Líneas | Localizadas antes → después | Texto exacto | Familia exacta | Conjunta |
|---|---:|---:|---:|---:|---:|
| c_008_digital | 18 | 17 → 18 | 16 → 18 | 16 → 18 | 16 → 18 |
| c_022_limpia | 28 | 27 → 28 | 23 → 24 | 25 → 27 | 22 → 23 |

Para reproducir la comparación, generar la partición `train` con `--n 24` y conservar los identificadores de la tabla en `muestra.json`. Ejecutar `prueba_fontatlas` con `RECREAR_COMO_APP=1` dos veces en destinos vacíos, con y sin el bloqueo del separador, manteniendo activo el ajuste de cifras en ambos casos. Para cada ID, usar `cifras` sobre la referencia y la predicción de esa imagen y `comparacion` sobre los dos resultados de [cifras_comparar.py](../cifras_comparar.py).
