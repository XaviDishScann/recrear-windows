# Afinar contornos en AVX2

[El comparador](../../prueba/medir_afinando.py) ejecuta la misma [sonda](../../codigo/nucleo/src/bin/medir_afinando.rs) enlazada con dos versiones del núcleo. Alterna el orden AB y BA. Cada proceso abre la imagen, la recrea con el motor fiel, afina hasta la parada natural y aplica la corrección exacta por separado. No se descarta la primera ejecución.

## Serie sin compilaciones concurrentes

El 21 de diciembre de 2026 se repitió la medición después de detener las compilaciones y las demás pruebas intensivas. Se usaron los mismos binarios, cuatro trabajadores y el orden AB, BA. [Registro completo](avx2-aislada.json). Los tiempos son medianas en milisegundos. El tramo final representa el último 20 % de las tandas de cada ronda, sumado en cada ejecución.

| Entrada | Tiempo de afinado A → B | Reducción | Finales A → B | Reducción | Núcleos medios en los finales A → B |
|---|---:|---:|---:|---:|---:|
| microcontornos.png | 17467 → 15070 | 13.7 % | 4750 → 3949 | 16.9 % | 2.39 → 2.44 |
| controlnet_casa_lineas.png | 470 → 262 | 44.2 % | 204 → 54 | 73.6 % | 1.36 → 1.53 |
| openmoji_castillo.png | 4506 → 2580 | 42.7 % | 1367 → 658 | 51.8 % | 2.39 → 2.77 |

Se observaron 60 de 60 rondas sin diferencias entre versiones en las huellas de las formas SVG ni en el lienzo previo a la corrección. La ocupación media queda por debajo de cuatro núcleos. Hay dependencias entre zonas que se solapan, con menos trabajo ejecutable a la vez. El programa no introduce esperas activas para elevar el porcentaje.

En el [primer ensayo de microcontornos con compilaciones y otras pruebas simultáneas](avx2-estres-carga.json) la mediana de pared empeoró de 49 057 a 95 245 ms. El tiempo de CPU fue de 53 155 y 54 587 ms respectivamente. La contención varió mucho entre procesos. La repetición controlada permite separar ese efecto. Dos repeticiones por versión no permiten estimar el peor tiempo en el equipo de destino.

## Planificación y caché de curvas

El 21 de diciembre de 2026 se midió la base A, `0901855`, frente a B, la planificación de `11df9c6` más la reutilización de puntos y verbos de trazado y el nuevo cálculo del error RGB. Las huellas SHA-256 de los dos archivos modificados en B eran las siguientes.

| Archivo del núcleo | SHA-256 |
|---|---|
| `src/precision.rs` | `4c5d1c39243557bda9c6eab8f744e8eb70c7fde435d3dd949acd00cc6d64bf10` |
| `src/precision/ensayo.rs` | `a12ddbb4b45c23c470131751178ea6cf011bb31d5b2347d197938f3f406ccd2f` |

Se usó Linux x86-64 con cuatro trabajadores de Rayon, Rust 1.100.1, `target-cpu=x86-64-v3`, `opt-level=2`, 64 unidades de generación de código y las mismas dependencias precompiladas. Ambos binarios usaron AVX2 y FMA. La comparación mide los cambios de algoritmo en esa plataforma. No aísla el efecto de habilitar AVX2.

En las [16 ejecuciones sobre imágenes del corpus](avx2-curva.json) se alternaron AB, BA, AB y BA por imagen. Se observaron los extremos de los 64 tramos finales. Los tiempos son medianas en milisegundos.

| Imagen | Total A → B | Afinado A → B | CPU del afinado A → B | Suma de finales A → B | Núcleos medios en los finales A → B |
|---|---:|---:|---:|---:|---:|
| Casa | 1 364 → 1 039 | 985 → 765 | 1 007 → 674 | 354 → 155 | 0,91 → 0,79 |
| Castillo | 7 731 → 6 248 | 7 230 → 5 536 | 14 740 → 9 562 | 2 004 → 1 605 | 1,94 → 1,56 |

La mediana del afinado bajó un 22,4 % en la casa y un 23,4 % en el castillo. El consumo de CPU durante el afinado bajó un 33,1 % y un 35,1 % respectivamente. También bajó la ocupación media en los tramos finales. Había otras tareas en el servidor y se observaron hasta 26,7 ms entre muestras. El inicio registrado de los tramos varió entre el 80,46 % y el 95,45 % de las tandas en la casa, y entre el 80,00 % y el 80,70 % en el castillo. Los tiempos de los finales de la casa son especialmente sensibles a esa variación.

En las ocho ejecuciones de cada imagen coincidieron el SVG y el lienzo RGBA antes de corregir. En la casa, de 1 790 nodos probados se movieron 372 y los píxeles distintos pasaron de 517 a 171. En el castillo se movieron 3 800 de 18 379 y los píxeles distintos pasaron de 64 458 a 63 603. Quedaron **cero diferencias tras la corrección exacta** en ambos modos de dibujo internos. El resultado anterior a la corrección muestra la diferencia que aún debe cubrir esa capa.

## Primer ensayo en CPU compartida, solo planificación

El 21 de diciembre de 2026 se compararon `0901855` y `11df9c6` en Linux x86-64 con cuatro trabajadores de Rayon. Se compilaron núcleo y sonda con Rust 1.100.1, `target-cpu=x86-64-v3`, `opt-level=2`, 64 unidades de generación de código y las mismas dependencias. Las [ocho ejecuciones completas](avx2-compartida.json) incluyen dos mediciones de cada versión por imagen, en orden AB y BA. Se observaron los dos extremos en 32 de 32 rondas.

| Imagen | Mediana del afinado A → B | Mediana de la suma de finales A → B | CPU de los finales A → B, mediana | Núcleos medios en los finales A → B |
|---|---:|---:|---:|---:|
| Casa | 1 774 → 1 477 ms | 640 → 295 ms | 342 → 168 ms | 0,53 → 0,57 |
| Castillo | 15 205 → 15 108 ms | 4 474 → 3 899 ms | 3 840 → 3 591 ms | 0,86 → 0,92 |

En cada imagen coincidieron las huellas del SVG y del lienzo antes de la corrección en las cuatro ejecuciones. Al contar cualquier diferencia RGBA entre original y lienzo, la casa pasó de 517 a 171 píxeles distintos y el castillo de 64 458 a 63 603. Tras corregir quedaron cero diferencias en ambas imágenes en los dos modos de dibujo.

En el castillo el tiempo de afinado completo apenas cambió, aunque el tramo final fue más corto. Las dos repeticiones, la carga simultánea de otros procesos y el muestreo discreto limitan la interpretación de los tiempos. El mayor intervalo entre muestras en los tramos fue de 25,6 ms. La medida de ocupación describe este servidor compartido y no permite inferir cuántos núcleos usará una instalación en Windows.

## Qué mide

- `afinar.real_ms` mide el tiempo transcurrido durante el afinado. `cpu_ms` suma el tiempo de usuario y sistema de los hilos del proceso y resta el del observador. `nucleos_medios` divide esos milisegundos de CPU por los de reloj. Incluye esperas activas. Un valor alto por sí solo no demuestra más trabajo útil.
- `total_ms` suma recreación, afinado y corrección. Excluye lectura del archivo y las comprobaciones adicionales de la sonda. El tiempo percibido en la ventana puede ser distinto.
- `rondas[].final` va desde la primera observación con al menos el 80 % de las tandas terminadas hasta la primera con el 100 %. El observador solicita una lectura de `Control::progreso` cada milisegundo. `inicio_hechas`, `tandas`, `muestras` e `intervalo_max_ms` permiten revisar la resolución real. Con pocas tandas se puede superar el 80 % antes de la primera observación. Si falta un extremo, la prueba marca error sin interpolar.
- El campo `final` de una ejecución suma esos intervalos de todas sus rondas. Las medianas comparan ejecuciones completas. Los promedios de núcleos de los resúmenes dividen la suma de tiempos de CPU por la suma de tiempos reales.
- El comparador exige los mismos SHA-256 de la entrada decodificada y de las formas afinadas tanto en SVG como en RGBA, antes de corregir. Comprueba además los nodos probados y movidos, las tandas de cada ronda y los píxeles que difieren antes y después de afinar. Tras la corrección deben quedar cero diferencias con los dos modos de dibujo internos. La medición no usa un visor SVG externo.

## Repetir en Windows

Usar PowerShell desde la raíz, en una CPU compatible con x86-64-v3 y con el entorno de [compilación](../../COMPILAR.md) ya preparado. El código de la sonda se copia a una carpeta temporal de la versión anterior. Esperar a que terminen las dos compilaciones antes de iniciar la medición.

```powershell
$dir = Join-Path $env:TEMP ("afinado-ab-" + [guid]::NewGuid())
git worktree add --detach $dir 0901855334662f0597bc8cf3204afc816b4e3fe4
Copy-Item codigo/nucleo/src/bin/medir_afinando.rs "$dir/codigo/nucleo/src/bin"
$env:RUSTFLAGS = "-Ctarget-cpu=x86-64-v3"
$env:CC_x86_64_pc_windows_msvc = "clang-cl"
cargo build --manifest-path "$dir/codigo/nucleo/Cargo.toml" --target-dir "$dir/a" --release --locked --bin medir_afinando
cargo build --manifest-path codigo/nucleo/Cargo.toml --target-dir "$dir/b" --release --locked --bin medir_afinando
python prueba/medir_afinando.py "$dir/a/release/medir_afinando.exe" "$dir/b/release/medir_afinando.exe" --hilos 4 --repeticiones 4 --salida "$dir/medidas.json"
```

Por defecto entran `controlnet_casa_lineas.png` y `openmoji_castillo.png`. Para examinar otros documentos, añadir sus rutas después de los dos ejecutables y antes de las opciones. El límite de seguridad por proceso es de 1 800 segundos y se configura con `--limite`. Un proceso interrumpido no cuenta como una medición correcta.

### Generar y repetir el caso de estrés

El [generador](../../prueba/patron_afinando.py) dibuja tres curvas cúbicas que se cruzan, 54 anillos, 18 etiquetas numéricas y texto con acentos y símbolos de medida. Renderiza a cuatro veces el tamaño y reduce a 288 × 144 píxeles. La opción `--factor` repite el patrón en cada eje sin engrosar los trazos.

Se usaron Pillow 13.0.0 con FreeType 2.14.3 y las fuentes Arimo y Tinos de Fontsource 5.3.1. La variable `RECREAR_FUENTES` debe apuntar a la carpeta `fuentes` que prepara [preparar_texto.py](../../prueba/preparar_texto.py).

```powershell
python prueba/patron_afinando.py $env:RECREAR_FUENTES "$dir/microcontornos.png"
python prueba/medir_afinando.py "$dir/a/release/medir_afinando.exe" "$dir/b/release/medir_afinando.exe" "$dir/microcontornos.png" --hilos 4 --repeticiones 2 --salida "$dir/micro.json"
```

El SHA-256 del PNG de referencia es `18899e72a2caafeeca3958c1fedb554a9489f64f6350ece1116cd3f9f7e0e832`. Si cambia el codificador, se puede comparar también `entrada_rgba_sha256` para verificar la igualdad de los píxeles decodificados.
