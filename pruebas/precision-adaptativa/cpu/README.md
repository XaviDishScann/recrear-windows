# Afinado, análisis del equipo y comparación de píxeles

El [registro de AVX2](afinando.json) incluye 18 ejecuciones en Linux x86-64 con cuatro trabajadores. Se alternó AB, BA y AB por imagen. A usa el código de `7fc873b` y B incorpora la cola por coste, la lectura en el orden nativo de color y el comparador por bloques de esta candidata. Se compilaron con Rust 1.100.1, nivel de optimización 2, 64 unidades de generación de código y destino x86-64-v3, con las mismas dependencias. Se usó la [sonda del núcleo](../../../codigo/nucleo/src/bin/medir_afinando.rs), el [generador de microcontornos](../../../prueba/patron_afinando.py) y el [comparador de ejecuciones](../../../prueba/medir_afinando.py) con tres repeticiones y cuatro hilos.

Los tiempos son medianas de pared en milisegundos. La columna final suma por ejecución los tramos observados desde el 80 % hasta el 100 % de las tandas de cada ronda y toma la mediana de esas sumas. La ocupación agrega los tiempos de CPU de todos los finales de cada variante y divide entre su duración total. Se descuenta el hilo observador.

| Lámina | Afinado A → B | Final A → B | Hilos equivalentes al final A → B |
|---|---:|---:|---:|
| Casa | 403,19 → 267,99 | 80,57 → 67,83 | 1,56 → 1,36 |
| Castillo | 3408,44 → 3085,49 | 893,13 → 813,56 | 2,55 → 2,61 |
| Microcontornos | 16770,60 → 15090,46 | 4550,78 → 4063,95 | 2,40 → 2,41 |

No hubo discrepancias en las huellas del SVG de formas o en el RGBA previo a la corrección. El control adicional de la casa con [uno, cuatro y ocho hilos](paralelismo.json) dio la misma salida. Es un servidor compartido con otras pruebas en ejecución. Hay dispersión entre repeticiones, sobre todo en la casa. En microcontornos la tercera repetición fue más lenta con B que con A. Estas mediciones no predicen la velocidad de un procesador Windows concreto.

La cola prioriza las tandas más costosas dentro de cada grupo independiente. Las zonas que se solapan conservan sus dependencias de escritura. Los movimientos de un mismo nodo dependen del error del movimiento anterior. Cuando quedan pocas tareas independientes se agota el paralelismo disponible. Una espera activa también consumiría CPU y no terminaría el trabajo antes. El panel mide el tiempo de CPU del proceso completo, incluida la interfaz, y la velocidad de las tandas. Es una medición distinta a la de la sonda.

## Operaciones del comparador

Se comparó el [núcleo RGB](../../../codigo/nucleo/src/comparar.rs) en memoria con su versión de `7fc873b`. El [programa](comparador.rs) genera una imagen de 3841 × 2161 con una semilla fija y dos copias deformadas en canales que incluyen el alfa. Comprueba la igualdad de todas las salidas, incluso la última fracción del bloque. Una pareja de calentamiento y diez parejas medidas por operación, en orden alterno. [Tiempos por pareja en microsegundos](comparador.json). Medianas con cuatro trabajadores en el mismo servidor compartido.

| Operación | A en ms | B en ms |
|---|---:|---:|
| Mapa y recuento | 17,791 | 5,384 |
| Solo recuento | 6,546 | 1,246 |
| Máscara de corrección | 14,215 | 4,203 |

Para repetir la prueba se copian las dos versiones del módulo en una carpeta temporal como `base.rs` y `candidata.rs`, junto a `comparador.rs`. Se compila como programa Rust 2024 con Rayon en el ámbito y las opciones del ensayo de AVX2. El programa termina con un error si difiere una salida. Esta prueba excluye decodificación, dibujo, transferencias de GPU y exportación.

## Recursos de Windows

Se consulta la [topología de Windows](https://learn.microsoft.com/windows/win32/api/processthreadsapi/nf-processthreadsapi-getsystemcpusetinformation) y se validan tamaños, grupos, procesadores reservados y afinidad. El número de trabajadores respeta el [paralelismo disponible](https://doc.rust-lang.org/std/thread/fn.available_parallelism.html) y una configuración explícita de Rayon. La ventana informa del equipo detectado. El tamaño de lote se limita por memoria física disponible y se vuelve a consultar entre lotes. La [decisión de usar GPU](../gpu/) se mide por operación.
