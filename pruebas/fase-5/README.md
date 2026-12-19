# Fase 5: comparación de píxeles en la GPU

Rama `gpu-fase5`. Código en `codigo/gpu` (crate `recrear-gpu`) y el punto de enchufe en
`codigo/nucleo/src/comparar.rs`.

## Qué va en la GPU y qué no

- **En la GPU** (sombreadores WGSL con solo números enteros, así que el resultado no depende
  del fabricante): el mapa de píxeles distintos a tamaño completo, la cuenta de píxeles
  distintos de «Precisión máxima», la máscara de corrección (lienzo y SVG contra el original),
  la comprobación de vecinos de la exacta robusta y la vista «Diferencias».
- **En la CPU**, sin cambios: el núcleo, PatchMatch y todo el dibujo con Skia. El dibujo en GPU
  suaviza bordes de otra forma y daría píxeles distintos, así que no entra.
- Sin GPU, o con `RECREAR_SIN_GPU=1`, todo va por el camino de CPU de siempre. Al arrancar,
  la GPU pasa una autoprueba contra la CPU; si falla, no se usa.
- Solo se usa en imágenes de 2 000 000 px o más (`RECREAR_GPU_MIN_PX`) y nunca en una GPU de
  software salvo `RECREAR_GPU_SOFTWARE=1`.

## Resultado: idéntico en todo el corpus

Corpus de `recrear-prueba` (train y holdout), 453 imágenes PNG/JPG ordenadas por tamaño.

| Parte | Cómo | Imágenes | Iguales | Fallan igual en las dos | Distintas |
|---|---|---|---|---|---|
| Menos de 100 000 px | «Precisión máxima» completa: main contra la rama con GPU (SVG byte a byte y todas las cifras) | 335 | 230 | 105 | **0** |
| 100 000 px o más | Exacta de main contra exacta con GPU, y cada operación de comparación CPU contra GPU | 52 de 119 (sigue) | 46 | 6 | **0** |

Las 230 iguales terminan con 0 píxeles distintos. Las 105 que fallan son archivos dañados a
propósito del corpus; las dos versiones dan el mismo error.

GPU usada aquí: lavapipe (Vulkan por software). En GitHub, Windows con WARP (DirectX 12 por
software): autoprueba bien, `cargo test` bien, las 3 imágenes de
`prueba/precision-maxima-sha256.txt` dan el mismo SHA-256 y 14 de 14 exactas iguales
(`prueba/gpu.py`, flujo `gpu-windows.yml`).

## Velocidad

En `efail-text` (612×792, 4 hilos) «Precisión máxima» tarda 5,6 s. El afinado hace 342 298
evaluaciones y el 92 % del tiempo es dibujar con Skia; comparar a tamaño completo son unos
4 ms por ronda. Por eso la GPU no puede ahorrar más de un 1 % ahí: lo caro es el dibujo, que
tiene que quedarse en la CPU para que el resultado sea idéntico.

Tiempos por etapa en CPU (efail-text): mapa 0,87 ms, distintos 2,58 ms, corregir 1,03 ms,
diferencias 1,19 ms, vecinos 12,12 ms. En una GPU real esto baja a décimas de milisegundo; en
fotos grandes la ganancia es mayor, pero sigue siendo pequeña frente al dibujo.

## Falta probar en Windows con GPU real

En el PC de Xavi (i5-12400F, GPU AMD): `gpu_info`, `cargo test` en `codigo/gpu` y
`python prueba/gpu.py`. Eso da la velocidad real y confirma que la autoprueba pasa en AMD.
Queda para la fase 9.

## Pendiente tras unir con la fase 4

Instalar la GPU al arrancar la app (`recrear_gpu::enchufe::instalar()`) y usarla en la vista
«Diferencias» del Estudio. Toca `codigo/app`, que es de la fase 4, así que va después de unir.
