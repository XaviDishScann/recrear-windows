# La misma lámina en PNG, JPEG, JPG, SVG y PDF

Se miden tres etapas por separado. La primera compara lo que abre Recrear con la lámina sintética sin comprimir. La segunda compara dos formas de abrir los mismos vectores. La tercera comprueba si Recrear conserva lo que logró abrir al recrear y exportar. Ninguna mide OCR, sustitución de caracteres ni la recuperación de información ausente en el original.

## Contenido y referencia

El [generador](generar.py) utiliza dos semillas y escalas de 1050 × 150 y 2100 × 300. Cambian las muestras de color y las secuencias de dígitos. Comparten la geometría. Cada lámina contiene dos rampas de 256 pasos, 252 campos de color, franjas de un píxel, 346 dígitos de mapa de bits a dos tamaños, tinta de bajo contraste y 24 conjuntos de anillos de grosor entre medio píxel y dos píxeles a escala base. Los cuatro lados tienen marcas de control.

La referencia RGB de ocho bits se calcula directamente con matrices. Los rectángulos respetan la cuadrícula. Cada disco se integra con 16 × 16 submuestras por píxel y se compone sobre el resultado previo. Esta convención de antialiasing es una referencia digital concreta. Otros métodos de composición de los bordes superpuestos pueden dar colores ligeramente distintos. El PDF y el SVG dibujan los elementos como primitivas, sin incrustar el PNG. PDF usa la aproximación de círculos de ReportLab. Los JPEG 27 y 67 usan 4:2:0 y el JPEG 96 usa 4:4:4. Estos niveles comparan configuraciones completas de compresión.

## Apertura frente a la fuente

[36 aperturas](resultados.json) de 24 contenidos en la configuración ordinaria. Se cambiaron los sufijos JPG y JPEG conservando exactamente los bytes. En los doce pares se obtuvo el mismo RGBA. Cada par contribuye una sola vez a la tabla.

| Archivo | Exactos a 1× | Dentro de ±8 a 1× | Tinta dentro de ±8 a 1× | Exactos a 2× | Dentro de ±8 a 2× | Tinta dentro de ±8 a 2× |
|---|---:|---:|---:|---:|---:|---:|
| PNG | 100 % | 100 % | 100 % | 100 % | 100 % | 100 % |
| JPEG 27 | 0,50 % | 38,22 % | 5,69 % | 0,72 % | 51,86 % | 15,96 % |
| JPEG 67 | 1,06 % | 50,29 % | 12,04 % | 1,86 % | 63,87 % | 32,48 % |
| JPEG 96 | 3,70 % | 99,20 % | 97,86 % | 5,74 % | 99,81 % | 99,83 % |
| PDF | 89,11 % | 91,75 % | 100 % | 93,75 % | 95,22 % | 100 % |
| SVG | 90,04 % | 95,80 % | 100 % | 94,31 % | 98,06 % | 100 % |

«Dentro de ±8» exige como máximo ocho niveles de diferencia en **cada** canal. «Tinta» toma únicamente los píxeles coloreados de los dígitos de referencia. Las columnas de JPEG incluyen la pérdida de compresión antes de que el archivo llegue al programa. Los cambios entre escalas no implican recuperación automática del JPEG pequeño. Ambos tamaños se generan desde la geometría.

## Supermuestreo vectorial opcional

[32 aperturas de los lectores](vectorial.json) en los niveles 1, 2, 4 y 8 por eje. La tabla compara 1× y el mayor nivel efectivo al pedir 8×. Se conserva el tamaño de trabajo. La integración de cobertura promedia los canales del bloque con un redondeo final. SVG usa color premultiplicado y PDF dibuja sobre blanco. Las salidas ordinarias de estos lectores coincidieron en las métricas de las ocho combinaciones vectoriales del banco de apertura.

| Formato | Tamaño | Factor efectivo | Exactos | Dentro de ±8 | Error medio absoluto RGB / 255 | F1 de bordes |
|---|---|---:|---:|---:|---:|---:|
| PDF | 1050 × 150 | 8× | 89,11 → 89,78 % | 91,75 → 99,29 % | 1,711 → 0,285 | 95,28 → 99,18 % |
| SVG | 1050 × 150 | 8× | 90,04 → 91,93 % | 95,80 → 99,53 % | 0,643 → 0,124 | 96,77 → 99,75 % |
| PDF | 2100 × 300 | 4× | 93,75 → 94,09 % | 95,22 → 98,26 % | 1,120 → 0,281 | 94,24 → 98,45 % |
| SVG | 2100 × 300 | 4× | 94,31 → 96,07 % | 98,06 → 99,9994 % | 0,310 → 0,044 | 97,87 → 99,79 % |

Se registra un borde cuando dos píxeles vecinos horizontales o verticales difieren en 32 niveles o más en algún canal. La coincidencia requiere la misma pareja de coordenadas y dirección. F1 se calcula como `2 VP / (2 VP + FP + FN)`, sumando los recuentos de las dos semillas antes de dividir. El acierto en los píxeles de tinta fue 100 % a ±8 en todos los niveles de estos dos formatos.

La apertura normal utiliza 1×. Se puede solicitar otro nivel por apertura o con `RECREAR_SUPERMUESTREO`. En los archivos raster independientes se mantiene 1×. El factor de SVG y PDF baja si la cuadrícula intermedia superaría 16 millones de muestras, 65 535 muestras por lado o el presupuesto de memoria. Se estiman 32 bytes por muestra y se respeta como máximo la cuarta parte de la RAM disponible. Es un presupuesto del raster intermedio. Las fuentes, trazos e imágenes incrustadas pueden necesitar más memoria. Un documento mixto puede suavizar fotografías incrustadas, por lo que conviene comprobarlo frente a la apertura ordinaria. Se mide calidad y no se presupone una ganancia de velocidad.

El PDF de texto de control mantuvo dimensiones de 1652 × 2338 a 200 ppp y tramos idénticos en la primera página a 2× efectivo. Se corrigió un truncamiento separado del supermuestreo. Una página de 378 × 45 pt se abría a 1050 × 124 por un producto en coma flotante de 32 bits. Ahora conserva la última fila y mide 1050 × 125. Se compararon ambos renderizados a 1× sobre las dos páginas del PDF de control y las cuatro láminas sin diferencias en RGBA. Se comprueba también que una página excesivamente alargada devuelva un aviso antes de truncar su lado.

## Recrear y exportar

La [sonda de aplicación](sonda.rs) usa el motor fiel en modo exacto. Se verificaron las seis configuraciones de contenido de la primera semilla a escala base y cuatro al doble de tamaño. Para contener el coste del segundo grupo se eligió la variante JPEG de mayor pérdida junto a PNG, PDF y SVG. Las otras 26 aperturas se miden solo al abrir.

Las diez ejecuciones dieron **cero diferencias en 3.465.000 píxeles por vía** al comparar el RGBA abierto con el lienzo, el PNG exportado y el SVG rasterizado por resvg. Las vías comparten el mismo conjunto de píxeles. Se usó la apertura ordinaria. En JPEG 27 a escala base, las formas solas coincidieron en el 0,465 % y la corrección cubrió 157.411 de los 157.500 píxeles. Exportar sin cambios reproduce también las pérdidas del archivo de entrada.

## Repetición

Linux x86-64, Rust 1.100.1, NumPy 2.3.5, Pillow 13.0.0 y ReportLab 4.4.10. Un hilo de Rayon. La sonda de recreación se enlazó con la biblioteca compilada por Cargo de `7fc873b`. El ensayo del supermuestreo enlazó los módulos de lectura modificados de esta rama con sus dependencias compiladas. Las cifras no corresponden a una medición de la velocidad ni de equipos Windows.

Desde una copia temporal limpia del repositorio con los [requisitos de compilación](../../../COMPILAR.md) y el catálogo en `RECREAR_FUENTES`, este ejemplo compila las dos sondas como ejemplos de Cargo, fuera de los binarios distribuidos de Recrear. Los directorios de salida deben ser nuevos en cada ejecución. La memoria disponible puede cambiar los niveles efectivos. Se guardan las solicitudes y los niveles reales.

```powershell
$F = "pruebas/precision-adaptativa/formatos"
$D = Join-Path $env:TEMP ("formatos-" + [guid]::NewGuid())
$env:RAYON_NUM_THREADS = "1"
$env:RECREAR_SUPERMUESTREO = "1"
New-Item -ItemType Directory -Force -Path "codigo/app/examples" | Out-Null
Copy-Item "$F/sonda.rs" "codigo/app/examples/sonda_formatos.rs"
Copy-Item "$F/vector.rs" "codigo/app/examples/sonda_vector.rs"
cargo build --locked --release --manifest-path codigo/app/Cargo.toml --target-dir "$D/cargo" --example sonda_formatos --example sonda_vector
python -I "$F/generar.py" "$D/laminas"
python -I "$F/ejecutar.py" "$D/cargo/release/examples/sonda_formatos.exe" "$D/laminas" "$D/salidas"
python -I "$F/medir.py" "$D/laminas" "$D/salidas" | Set-Content -Encoding ascii "$D/resultados.json"
python -I "$F/vectorial.py" "$D/cargo/release/examples/sonda_vector.exe" "$D/laminas" "$D/muestreo" | Set-Content -Encoding ascii "$D/vectorial.json"
python -I "$F/resumir.py" "$D/resultados.json" "$D/vectorial.json"
python -I "$F/test_medir.py"
```

Se pueden recalcular los resúmenes sin compilar con `python -I resumir.py resultados.json vectorial.json` desde esta carpeta. Los seis controles del evaluador incluyen un desplazamiento de un píxel, un cambio en un solo canal, color alfa, dimensiones, búferes truncados y series incompletas.
