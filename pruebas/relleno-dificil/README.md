# Relleno con el fondo original oculto

La medida es el color del píxel que habría quedado visible al retirar una oclusión. Se guarda una copia limpia para evaluar y se sustituye **toda** la región por magenta antes de construir la escena o llamar al motor. La máscara se conoce de antemano. Ningún método recibe la copia limpia. Los [76 registros](resultados.tsv) incluyen los casos difíciles y los controles.

## Borrar zona en el editor

Cada caso mide 192 × 192 px, con un rectángulo de 68 × 62 px oculto. Se evalúa el lienzo final, después de convertir el relleno a piezas. También se comprueba selección, repintado completo, deshacer y rehacer. La configuración «con red» permite usar MI-GAN si el selector lo considera necesario. Ambas configuraciones pueden resolver una zona sin consultar la red.

| Código de Estudio | Píxeles exactos dentro | Hasta ±8 por canal | Error medio absoluto | PSNR |
|---|---:|---:|---:|---:|
| 0901855 sin red | 19.058/42.160 (45,20 %) | 67,73 % | 10,27 | 20,75 dB |
| Con continuidad sin red | 25.639/42.160 (60,81 %) | 69,18 % | 8,72 | 22,20 dB |
| 0901855 con red | 79/42.160 (0,19 %) | 20,91 % | 28,23 | 14,71 dB |
| Con continuidad con red | 21.144/42.160 (50,15 %) | 60,41 % | 12,66 | 18,61 dB |

Cada fila incluye los diez casos completos. En cada fila se conservaron los 326.480 píxeles exteriores. La [regla de continuidad](../../codigo/estudio/src/escena/continuidad.rs) recuperó 21.080/21.080 píxeles de cinco estructuras conocidas, un degradado diagonal, otro no lineal por ejes, bandas oblicuas desiguales, rejilla girada y mosaico. Antes acertaban 14.499 sin red y 15 con red. En los otros cinco casos, degradado radial, cambio de fase, grano y dos recortes fotográficos, las métricas individuales coinciden con la base en cada modo. El cuadro incluye todos sus errores.

La regla examina solo un marco exterior de 8 a 36 px por lado. Verifica los colores visibles sin tolerancia, busca al menos tres repeticiones a ambos lados para patrones periódicos y comprueba la fase al otro lado del hueco. Puede prolongar líneas finas de tabla, traslaciones enteras oblicuas y cambios de tono independientes por eje. Si falta contexto, hay contradicciones o se necesitan más de 256 colores, se conserva la ruta general. Una regla coherente en el marco puede dejar de cumplirse en la zona oculta.

En la [prueba más sencilla](../../codigo/estudio/tests/relleno.rs), nueve fondos y dos colores de oclusión dan 18 zonas. El editor nuevo acertó los 31.464 píxeles ocultos y conservó los 117.144 exteriores. La base acertó 29.924 sin red y 3.736 con red. Las dos oclusiones verifican la independencia del color tapado y repiten los mismos nueve fondos.

## Máscaras irregulares sobre fotografías

Cuatro recortes de 192 × 192 de [hombre](../../prueba/imagenes/controlnet_hombre.png) y [pájaro](../../prueba/imagenes/controlnet_pajaro.png), con tres máscaras cada uno. La tinta procede de las dos imágenes escaneadas de scikit-image y la silueta del alfa de la mariposa de OpenMoji del repositorio. Se dilata cada máscara un píxel en cuatro direcciones. El [ensayo](../../codigo/estudio/tests/relleno_dificil.rs) fija recortes, umbrales y tamaños. Mide directamente las salidas RGB de los motores redondeadas a 8 bits, antes de crear las piezas del editor.

| Motor aislado | Exactos dentro | Hasta ±8 por canal | Error medio absoluto | PSNR |
|---|---:|---:|---:|---:|
| Parches | 1.659/32.032 (5,18 %) | 10,26 % | 23,01 | 18,18 dB |
| MI-GAN | 14/32.032 (0,04 %) | 24,84 % | 20,32 | 18,55 dB |
| Armónico, control | 46/32.032 (0,14 %) | 26,90 % | 17,38 | 20,23 dB |

Cada motor conservó los 410.336 píxeles exteriores. La interpolación armónica reduce el error medio respecto a la red en 11 de 12 recortes con máscara, pero en el manuscrito sobre el cabello del hombre pasa de 10,29 a 10,80. También acierta menos colores exactos que la copia de parches. Se mantiene el selector de fotografías. Validarlo con regiones cercanas ocultadas artificialmente requeriría medir el coste de inferencias adicionales y probarlo en imágenes independientes.

**Alcance.** Son dos fotos con paleta indexada y máscaras conocidas. Las muestras repiten contenido y algunos recortes coinciden con los usados en el editor. Los patrones se usaron durante el desarrollo. No hay reserva independiente. La prueba no mide detección automática de objetos, OCR ni recuperación de detalles invisibles en fotografías nuevas.

## Medida y reproducción

Se cuentan píxeles RGBA exactos dentro y cambios RGBA fuera. La columna ±8 admite un error absoluto máximo de 8 en **cada** canal RGB. El error medio absoluto divide la suma de errores por tres veces el área oculta. El PSNR usa el error cuadrático medio de esos mismos canales y un máximo de 255. Se suman primero los errores de todos los casos de cada fila. Una coincidencia completa da PSNR infinito.

La comparación local se hizo en Linux x86-64 con Rust 1.100.1 y las mismas bibliotecas compiladas para ambas versiones de Estudio, incluida tract-onnx 0.22.7. Se enlazaron con rustc las fuentes del editor de 0901855 y, para la versión nueva, las de 11df9c6 con el cambio en Borrar zona. Esto aísla el cambio del editor. El binario distribuido de 0901855 puede tener otras dependencias. El modelo migan.onnx utilizado tiene SHA-256 `593eba0b7e04730f1b61c0a3cbca68d97d8d6a7ff5c6a44a7b9d7fcd880fc5ae`.

Desde la raíz, `python pruebas/relleno-dificil/verificar.py` recalcula las tablas del ensayo difícil, comprueba identificadores, duplicados, áreas, cambios exteriores y regresiones por caso de edición. Para repetirlo con el [entorno de compilación](../../COMPILAR.md) preparado y `RECREAR_MODELOS` apuntando a la carpeta del modelo, usar en PowerShell lo siguiente.

```powershell
$crate = "codigo/estudio/Cargo.toml"
$env:RECREAR_SIN_RELLENO_NN = "1"
cargo test --manifest-path $crate --release --locked --test relleno_dificil -- --ignored --nocapture --test-threads=1 | Set-Content -Encoding utf8 sin-red.log
$env:RECREAR_SIN_RELLENO_NN = "0"
cargo test --manifest-path $crate --release --locked --test relleno_dificil -- --ignored --nocapture --test-threads=1 | Set-Content -Encoding utf8 con-red.log
python pruebas/relleno-dificil/verificar.py --actual sin-red.log con-red.log --salida nueva.tsv
```

La medición falla si falta el modelo al solicitar la red. Para recalcular también la base, usar una copia temporal del árbol actual, sustituir **solo** `codigo/estudio/src` en esa copia por el contenido del mismo directorio en `0901855`, conservar las dependencias y las pruebas actuales, repetir las dos ejecuciones y pasar sus registros con `--base base-sin-red.log base-con-red.log`. Sin esa opción se conserva la base archivada. Las pruebas predeterminadas cubren las 18 oclusiones simples y cinco estructuras complejas sin exigir modelo.
