# Elección automática de CPU y GPU

La [conexión con el motor](../../../codigo/gpu/src/enchufe.rs) antes elegía la gráfica a partir de dos millones de píxeles en todos los equipos compatibles. Ahora [mide las dos rutas](../../../codigo/gpu/src/enchufe/calibrar.rs) con el equipo en uso. La ventana sigue utilizando la CPU mientras el hilo de instalación termina las comprobaciones. Cada sesión ya iniciada mantiene el mismo comparador.

Se cronometran dos operaciones independientes.

- **Sesión.** Se sube el original una vez por ensayo de GPU. Se generan un mapa de errores, dos recuentos y una máscara de corrección. Se incluyen las transferencias, la espera, la lectura del resultado y la expansión de bits a bytes.
- **Vecinos.** Se mide la máscara de bordes 3 × 3. La referencia en CPU es la máscara explícita de `cpu::vecinos`. En el núcleo la CPU también puede evaluar los vecinos directamente al formar tramos. La medición de la máscara aislada aproxima ese coste.

La calibración usa entradas sintéticas con colores uniformes, detalles finos, variaciones de uno o varios niveles y cambios exclusivos del canal alfa. Prueba anchos impares de 1.023 × 512 y 2.049 × 1.024 para incluir la última palabra parcial de cada fila. En cada tamaño se alternan tres pares CPU/GPU, GPU/CPU y CPU/GPU. Una diferencia en una máscara o un recuento descarta toda la gráfica. Para usarla, su tiempo debe ser al menos un 15 % menor en la mediana y en al menos dos de los tres pares del tamaño mayor. Si cumple también en el menor, se habilita desde 523.776 píxeles. Si solo cumple en el mayor, desde 2.098.176. En cualquier otro caso continúa la CPU. Son umbrales de decisión, sin promesa de aceleración en datos distintos.

El perfil se calcula una vez al abrir la aplicación. Se conserva la CPU si quedan menos de 384 MiB de RAM libre al iniciar una talla o si ya ha pasado un segundo antes de comenzar otro par. No se cancela una transferencia en curso. El informe del comparador incluye la ruta para cada operación. `RECREAR_GPU_MIN_PX` permite fijar ambos umbrales manualmente después de la autoprueba. `RECREAR_SIN_GPU=1` conserva la CPU. La emulación continúa excluida por defecto.

## Cómo repetirlo

Desde la raíz, con la compilación de Recrear disponible, se pueden ejecutar los siguientes controles. El ensayo explícito de hardware mide también cuando la única gráfica disponible es de software, sin el límite de tiempo de la aplicación. En ese caso mide la paridad y el coste de la emulación. No permite estimar el rendimiento de AMD, Intel o Nvidia físicas.

```powershell
cd codigo/gpu
cargo test --release --locked --lib --test igual -- --nocapture
cargo test --release --locked --lib medir_adaptador -- --ignored --nocapture
cargo test --release --locked --lib medir_expansion -- --ignored --nocapture
```

La [prueba de integración de Windows](../../../prueba/gpu.py) mantiene `RECREAR_GPU_MIN_PX=0` para forzar la ruta de gráfica, incluso en WARP. Así una preferencia automática por CPU nunca convierte una comparación de GPU en dos ejecuciones de CPU.

## Referencias de diseño

El criterio de incluir las transferencias y la sincronización usa la [guía de rendimiento de NVIDIA](https://docs.nvidia.com/cuda/cuda-c-best-practices-guide/index.html#data-transfer-between-host-and-device) y la [documentación del búfer de wgpu](https://docs.rs/wgpu/latest/wgpu/struct.Buffer.html#mapping-buffers). La implementación usa wgpu, independiente del fabricante.

## Datos medidos el 21 de diciembre de 2026

Se usó Linux x86-64, Rust 1.100.1, compilación release con nivel de optimización 2, sin LTO, 64 unidades de compilación, un trabajador Rayon y un hilo en llvmpipe. Había otras tareas concurrentes. Las mediciones absolutas pueden variar entre ejecuciones.

La [conversión de bits](../../../codigo/gpu/src/mascara.rs) utiliza una tabla de 2 KiB. El test comprueba los 256 posibles octetos y filas de 0 a 129 píxeles. Se midieron ocho pares alternados por tamaño. La mediana incluye la reserva y el desempaquetado de la máscara, sin transferencias ni otros pasos de la aplicación. [Muestras individuales](medidas.json).

| Máscara | Antes, ms | Ahora, ms | Tiempo ahorrado |
|---|---:|---:|---:|
| 300 × 300 | 0,188 | 0,024 | 87,1 % |
| 1.023 × 512 | 0,363 | 0,040 | 88,9 % |
| 2.049 × 1.024 | 2,471 | 0,174 | 93,0 % |
| 3.840 × 2.160 | 5,190 | 0,654 | 87,4 % |
| 7.933 × 4.452 | 108,050 | 38,084 | 64,8 % |

La primera calibración, antes del cambio de comparador de CPU de esta revisión, eligió CPU para las dos operaciones. En la talla mayor la mediana para una sesión fue 66,384 ms en CPU y 93,641 ms con llvmpipe. Para vecinos fue 52,859 y 102,077 ms respectivamente. La igualdad se comprobó en las doce comparaciones, tres pares por talla y operación.

La [sonda de rutas](comprobar_rutas.py) compara una recreación completa, incluyendo la corrección y el SVG. Para repetirla desde la raíz del repositorio en Windows se puede ejecutar lo siguiente.

```powershell
cargo build --release --locked --manifest-path codigo/gpu/Cargo.toml --bin recrear_pm_gpu
python -I pruebas/precision-adaptativa/gpu/comprobar_rutas.py codigo/gpu/target/release/recrear_pm_gpu.exe
```

En `openmoji_castillo.png`, el binario del primer ensayo generó el mismo SHA-256 del SVG y cero píxeles diferentes en las cuatro rutas. Se probaron CPU, GPU forzada, GPU forzada con trozos de 512 KiB y modo automático. El modo automático optó por CPU. Esta medición usó llvmpipe. La aplicación solo admite emulación si se solicita expresamente.

La calibración se repitió con la nueva versión de `comparar.rs` enlazando directamente los módulos de CPU y equipo contra las dependencias ya compiladas de Cargo. Volvieron a coincidir las máscaras y cuentas de los doce pares. En la talla mayor la sesión midió 63,007 ms de mediana para CPU y 185,304 ms para llvmpipe. Se mantuvo la CPU para ambas operaciones. La carga externa varió entre las dos ejecuciones y no se atribuye una aceleración del conjunto a esa comparación.

También se forzó el camino de vecinos con trozos de 512 KiB en `comprobar_exacta`. Los tramos generados en la recreación coincidieron con los de la CPU en `controlnet_casa_lineas.png` (5.360), `openmoji_castillo.png` (11.177) y `skimage_texto_escaneado.png` (44.315).

## Repetición con el núcleo actualizado y Cargo

Con la versión nueva del comparador de CPU se recompiló la prueba de calibración completa con Cargo. Pasaron de nuevo 12 de 12 pares de máscaras y recuentos. Los tiempos son medianas de tres ensayos por fila. En todas las filas se seleccionó CPU.

| Tamaño | Prueba | CPU, ms | llvmpipe, ms |
|---|---|---:|---:|
| 1.023 × 512 | Sesión | 5,379 | 15,803 |
| 1.023 × 512 | Vecinos | 11,142 | 19,895 |
| 2.049 × 1.024 | Sesión | 20,166 | 77,767 |
| 2.049 × 1.024 | Vecinos | 35,840 | 77,006 |

La prueba explícita permite llvmpipe para comprobar la selección. En una ejecución normal la aplicación excluye el adaptador de software antes de calibrar.
