# Qué significa «1:1» en Recrear

La referencia es la imagen **abierta por la app** a su resolución de trabajo, con transparencia compuesta sobre blanco. Se exige igualdad en los cuatro canales RGBA y se valida el tamaño completo del búfer. Esto mide la apariencia con la corrección aplicada. La identificación de fuentes, la fidelidad de las formas solas y la calidad de una edición tienen pruebas distintas.

## Cobertura

En la [ejecución de Windows de 0901855](https://github.com/XaviDishScann/recrear-windows/actions/runs/50817330534/job/156830614133), la prueba original dio 40/40 en nueve formatos. Incluía 23 usos del motor fiel, 15 del anterior y dos llamadas para una imagen de 1×1 que usa solo el fondo. Los dos WebP ejercitaban variantes del mismo formato.

La nueva [prueba de recreación](../../prueba/fase3.py) pide ambos motores para cada una de 25 entradas. Separa los dos casos de 1×1 y comprueba cuál fue el motor efectivo en las otras 48 ejecuciones. Añade un PSD compuesto de 96×64 con cuatro colores conocidos. Además de las comparaciones con la imagen abierta, el lector de PSD se contrasta con los 6.144 píxeles esperados. Esta prueba cubre el compuesto RGB de 8 bits sin compresión.

En las tablas, `lienzo` y `resvg` cuentan los píxeles diferentes en la recreación de la app y en el SVG exportado y rasterizado por resvg. `svg_app` mide también la escena simulando las coordenadas del SVG con el motor fiel. El guion indica que esa simulación no existe en los demás casos. `nota_formas` mide las formas sin corrección y `corregidos` cuenta los píxeles cubiertos por la corrección, incluidos los bordes.

## Control local del núcleo anterior al nuevo afinado

Se ejecutó el [evaluador reforzado](../../prueba/windows.py) con los **binarios del núcleo de `0901855`** el 21 de diciembre de 2026. [Registro completo y huellas de ambos SVG](nucleo-linux-0901855.json). El resultado global fue **14 de 18** al exigir todas las condiciones simultáneamente.

| Comprobación | Resultado |
|---|---|
| SVG idéntico byte a byte en x86-64 y x86-64-v3 | 14/14 |
| Nota de las formas, piezas y bytes sin cambio respecto a la referencia | 14/14 |
| Solo formas con más del 96 % de píxeles iguales | 4/14, mediana por imagen 76,15 % |
| Precisión máxima con cero diferencias en lienzo y simulación SVG | 3/3, mismos recuentos de correcciones |
| Paquete editable con seis archivos y el mismo SVG | 1/1 |
| Casos dentro del límite de tiempo de la [línea base](../../prueba/linea-base.json) | 13/17 |

Los cuatro fallos fueron de tiempo. En formas, Hombre tardó 58,71 s y Pájaro 117,06 s. En precisión máxima, Cerebro tardó 100,86 s y Tortuga 95,38 s. Son tiempos de pared en Linux con compilaciones y otras pruebas simultáneas. El entorno y el perfil de compilación difieren de los del flujo de Windows. El registro conserva todos los fallos y los umbrales originales.

El control corrió en Linux x86-64 con Rust 1.100.1, skia-safe 0.159.0, optimización 2, sin LTO, 64 unidades de generación de código y dos hilos de Rayon sobre nueve CPU lógicas visibles. Se compilaron el núcleo y sus tres ejecutables para ambas arquitecturas enlazando dependencias comunes. En Windows, el flujo recompila también las dependencias con las opciones de cada arquitectura.

## Control local de los dos motores

[Tabla por archivo y motor](render-linux.tsv). **50 de las 50 ejecuciones previstas** completadas con cero diferencias tanto en el lienzo como en resvg. Se cotejaron 25.537.394 posiciones de píxel por vía de verificación, sumando las ejecuciones de los dos motores sobre las mismas entradas. Hubo 24 usos del motor fiel, 24 del anterior y 2 casos de fondo. Las 24 simulaciones SVG del motor fiel dieron cero diferencias.

En el motor fiel, las formas sin corregir coincidieron con 10.569.318 de 12.768.696 píxeles (82,78 %, ponderado por superficie). La capa de corrección cubrió 2.639.449 píxeles (20,67 %), incluidos bordes que ya coincidían. En `controlnet_pajaro.png`, con apenas 0,60 % de coincidencia de las formas, la capa cubrió 477.011 de los 477.144 píxeles. Aquí el resultado visual depende casi enteramente de la corrección.

Se enlazó en Linux el binario de prueba con los módulos `trabajo.rs` y `formatos.rs` de `11df9c6` y el núcleo compilado antes del cambio de planificación del afinado. El modo `exacta` prescinde de esa optimización. Se usaron Rust 1.100.1, resvg 0.51.0 y un hilo de Rayon. La tabla reúne las salidas por grupos de archivos, añade el motor solicitado y marca los avisos vacíos con un guion. La ventana, el OCR y el instalador se prueban por separado.

## Repetir

El flujo [Windows](../../.github/workflows/windows.yml) y [compilar.ps1](../../compilar.ps1) con `-Pruebas` generan los registros de calidad y las tablas. Para exigir AVX2 también al ejecutar [windows.py](../../prueba/windows.py) fuera de GitHub Actions, se puede añadir `--exigir-avx2`. Sin esa opción, los equipos sin la variante avanzada indican expresamente que no se midió el determinismo entre versiones.

Los controles de integridad del evaluador se ejecutan con `python -m unittest discover -s prueba -p test_integridad.py` en la raíz y `cargo test --release --locked --bin prueba_1a1` en `codigo/app`. Incluyen datos ausentes, filas duplicadas, dimensiones incorrectas, cambios de alfa, búferes truncados y falsa comparación entre CPU. Se contabilizan por separado de la calidad del programa.

## Contraste con el ejecutable de Cargo

Se repitieron 22 de las 50 filas con `prueba_1a1` enlazado por Cargo con la aplicación. Para ambos motores se usaron el PSD generado, las dos últimas imágenes de la lista y los ocho formatos adicionales. Se compararon todas las columnas de la tabla salvo duración y avisos. Las 22 coincidieron con el control por módulos. El SHA-256 del binario de Linux usado en este cruce fue `facda4bd28438243e8b99c9354c874052fd049838e4e1e136e621943b713f73b`.
