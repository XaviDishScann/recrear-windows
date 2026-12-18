# Recrear para Windows

Recrear como programa nativo de Windows, escrito en Rust (sin Chromium, Electron ni WebView).

- `codigo/nucleo`: el motor que recrea (mismo resultado byte a byte que la app web) y «Precisión máxima».
- `codigo/app`: la ventana (Abrir, Recrear, Precisión máxima, Diferencias, Guardar SVG, Guardar todo .zip).
- `prueba/`: la prueba real que corre en Windows en cada cambio:
  - las 14 imágenes de prueba de la app deben dar exactamente el SVG que da la app web en Chrome,
    dos veces: con la versión para CPU con AVX2 y forzando la versión para cualquier PC;
  - «Precisión máxima» debe dejar 0 píxeles distintos con el mismo SVG que en Linux;
  - el .zip de castillo debe tener los mismos 6 archivos que el de la app web.
- Matemáticas con redondeo correcto, como el JavaScript de Chrome: Metallic (Rust). La prueba
  `codigo/nucleo/tests/matematicas.rs` la compara con CORE-MATH, la referencia.
- Cada programa sale en dos versiones: `Recrear.exe` para cualquier PC y `Recrear-avx2.exe` para CPU con AVX2
  (Intel desde 2013, AMD desde 2015). Se abre `Recrear.exe`; si la CPU puede, pasa solo a la versión AVX2.

Cada vez que se sube un cambio, GitHub compila en un Windows real y deja `Recrear.exe` en la pestaña Actions,
dentro del archivo «recrear-windows» de esa ejecución.
