# Recrear para Windows

Recrear como programa nativo de Windows, escrito en Rust (sin Chromium, Electron ni WebView).

- `codigo/nucleo`: el motor que recrea (mismo resultado byte a byte que la app web) y «Precisión máxima».
- `codigo/app`: la ventana (Abrir, Recrear, Precisión máxima, Diferencias, Guardar SVG).
- `prueba/`: la prueba real que corre en Windows en cada cambio: las 14 imágenes de la REGLA 0 deben dar
  exactamente el SVG de la app web, y «Precisión máxima» debe dejar 0 píxeles distintos con el mismo SVG que en Linux.

Cada vez que se sube un cambio, GitHub compila en un Windows real y deja `Recrear.exe` en la pestaña Actions,
dentro del archivo «recrear-windows» de esa ejecución.
