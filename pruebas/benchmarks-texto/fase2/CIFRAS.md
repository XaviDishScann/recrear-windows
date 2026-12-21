# Cifras pequeñas en tablas y planos

La pregunta para el editor es cuántas celdas se recuperan con el texto, familia, grosor, cursiva y cuerpo correctos a la vez. Hay dos pruebas complementarias.

- La [prueba de componente](cifras-componente/) aísla el reconocimiento tipográfico. Recibe el texto y la caja correctos de cada celda.
- La prueba desde imagen recibe solo el PNG o JPEG. El texto de referencia se usa exclusivamente al puntuar. La lectura puede perder una línea, confundir una cifra o juntar dos celdas antes de la votación de la familia.

## Criterios

La referencia procede de `cifras_generar.py`, con semilla `7000 + k`. Las páginas pares sirven para desarrollo y las impares para validación. La pista limpia es PNG y la digital es la misma página guardada como JPEG. Las dos pistas contienen las mismas celdas. Su tamaño de muestra se informa por separado.

El emparejamiento de `boe_medir.py` asigna cada fragmento leído a una sola línea. Igual que en `cifras_medir.py`, se puntúan líneas con dos o más cifras y como máximo una letra. La comparación de texto aplica NFC y normaliza espacios consecutivos. El criterio de familia exacta exige el mismo nombre, incluso entre fuentes métricamente compatibles. El cuerpo se considera correcto con error relativo estrictamente inferior al 5 %. También se cuenta por separado el umbral del 10 %. La **coincidencia conjunta** exige texto, familia, grosor, cursiva y cuerpo al 5 % en la misma línea.

En `cifras_comparar.py` el denominador de cada métrica incluye **todas las líneas numéricas de referencia**, aun cuando el lector no encontró ninguna. Una página con `af: []` aporta cero aciertos. Una ejecución con IDs repetidos, faltantes, datos ajenos a la partición o errores de lectura se rechaza. La salida cuenta las líneas ganadas y perdidas para cada medida. En `por_pagina`, cada par de números indica los aciertos antes y después. Los porcentajes de tipografía de `cifras_medir.py` usan solo las encontradas y no son directamente comparables.

## Cómo repetir la comparación desde imágenes

Se usó Linux x86-64 con Python 3.12, Pillow 13.0.0, FreeType 2.14.3, RAQM 0.11.0, HarfBuzz 14.5.0, NumPy 2.3.5 y Tesseract 5.5.0. El catálogo de 215 familias libres, los idiomas y modelos proceden de `prueba/preparar_texto.py`. Los diseños sintéticos emplean 12 de las familias del catálogo, sin fuentes instaladas del sistema. No hay evidencia aquí sobre fuentes comerciales, otras colecciones, fotografías ni hardware de Windows.

Para aislar el voto tipográfico, se conserva la pila de `codigo/texto` del commit `0901855` con tract 0.21.21. Se usan el `doc.rs` y el módulo `doc/cifras.rs` de esta revisión sobre esa base. Se puede repetir el experimento con la pila de la aplicación actual si se identifica como una ejecución distinta.

Desde la raíz del repositorio, con el ejecutable de prueba ya compilado y los datos preparados en `DATOS`, este ejemplo compara la reserva. Usar una carpeta de resultados nueva en cada ejecución. El ejecutable reanuda los JSONL ya existentes.

```bash
F=pruebas/benchmarks-texto/fase2
PARTE=holdout
export RECREAR_MODELOS="$PWD/DATOS/modelos" OMP_THREAD_LIMIT=1 RAYON_NUM_THREADS=1
export RECREAR_COMO_APP=1 RECREAR_CPU_BASICA=1
unset RECREAR_SISTEMA RECREAR_SIN_AFINAR RECREAR_SIN_CORTO RECREAR_SIN_CUADRICULA
python3 -I "$F/cifras_generar.py" DATOS/fuentes M --n 24 --parte "$PARTE"
RECREAR_SIN_CUADRICULA=1 prueba_fontatlas DATOS/fuentes DATOS/tessdata M antes.jsonl
prueba_fontatlas DATOS/fuentes DATOS/tessdata M despues.jsonl
python3 -I "$F/cifras_comparar.py" M/muestra.json antes.jsonl despues.jsonl --parte "$PARTE"
python3 -I "$F/test_cifras_comparar.py"
```

La opción `--objetivo 96` del comparador exige al menos un 96 % en **cada medida de cada pista**. Devuelve el informe y un código de salida de fallo si alguna queda por debajo, usando los recuentos sin redondear. Con `--objetivo 100` basta una sola línea fallida para que la prueba falle.

El parámetro `--n` indica cuántas páginas habría antes de separar las partes. Con 24 se obtienen 12 páginas impares en las dos pistas, una por familia. Con 48 son 24 páginas impares y dos por familia. Hay que emplear el mismo valor para ambas versiones.

Para evitar repetir el OCR durante esta medición se guardaron las predicciones anteriores al voto, se aplicaron las dos decisiones al mismo estado y se volvió a ejecutar la separación de estilos. La salida de seis capturas de entrenamiento coincidió exactamente con la del programa de referencia sin instrumentar. El procedimiento anterior ejecuta ambas versiones de principio a fin y no requiere esas capturas.

## Resultados desde imágenes

Resultados del 21 de diciembre de 2026. Cada celda indica aciertos antes → después de activar el voto por ajuste a la cuadrícula. El porcentaje corresponde al resultado posterior al cambio.

### Entrenamiento · 6 páginas y 122 líneas numéricas por pista

Primeras 6 páginas de esta partición (c_000–c_010, `--n 12 --parte train`). [Recuentos por página y cambios de acierto a error](cifras-train.json).

| Medida | PNG | JPEG |
|---|---:|---:|
| Líneas encontradas | 122 → 122 (100,00 %) | 121 → 121 (99,18 %) |
| Texto exacto | 110 → 110 (90,16 %) | 104 → 104 (85,25 %) |
| Familia exacta | 66 → 108 (88,52 %) | 23 → 93 (76,23 %) |
| Grosor exacto | 97 → 113 (92,62 %) | 98 → 110 (90,16 %) |
| Cuerpo con error inferior al 5 % | 55 → 101 (82,79 %) | 22 → 90 (73,77 %) |
| Cuerpo con error inferior al 10 % | 84 → 112 (91,80 %) | 46 → 98 (80,33 %) |
| Coincidencia conjunta | 43 → 93 (76,23 %) | 9 → 83 (68,03 %) |

### Reserva · 12 páginas y 294 líneas numéricas por pista

Primeras 12 páginas de esta partición (c_001–c_023, `--n 24 --parte holdout`). [Recuentos por página y cambios de acierto a error](cifras-holdout.json).

| Medida | PNG | JPEG |
|---|---:|---:|
| Líneas encontradas | 271 → 271 (92,18 %) | 275 → 275 (93,54 %) |
| Texto exacto | 244 → 244 (82,99 %) | 246 → 246 (83,67 %) |
| Familia exacta | 178 → 250 (85,03 %) | 131 → 258 (87,76 %) |
| Grosor exacto | 238 → 255 (86,73 %) | 223 → 259 (88,10 %) |
| Cuerpo con error inferior al 5 % | 203 → 246 (83,67 %) | 158 → 259 (88,10 %) |
| Cuerpo con error inferior al 10 % | 223 → 257 (87,41 %) | 218 → 264 (89,80 %) |
| Coincidencia conjunta | 158 → 234 (79,59 %) | 107 → 239 (81,29 %) |

El conjunto de reserva se fijó antes de calcular sus resultados. La puntuación es por línea y las celdas de una página comparten familia, tamaño y condiciones de renderizado. La tasa observada en estas páginas no estima el rendimiento en todas las fuentes.

## Dónde sigue fallando

En reserva se ganaron 76 coincidencias conjuntas en PNG y 132 en JPEG, sin perder ninguna línea que ya cumpliera los cinco criterios. Las propiedades aisladas sí tienen retrocesos. En PNG se perdieron 3 aciertos de familia y 7 de grosor. En JPEG se perdieron 3 de grosor. En cada pista se perdieron dos aciertos de cuerpo al 5 %. Los JSON muestran mejoras y pérdidas por separado.

La lectura se mantuvo igual en las 588 observaciones de reserva. El detector omitió o fusionó celdas antes de identificar la fuente. En `c_003` (Tinos 14 px con bordes) devolvió «487-8545 433-8876 807-5790» como una sola línea en la primera fila del PNG. Solo se recuperó el texto exacto en 1/12 celdas de esa página en PNG y 2/12 en JPEG. La [prueba de edición localizada](estres-documentos/) verifica si el texto reconocido se puede sustituir donde corresponde y cuánto cambia el resto de la imagen.
