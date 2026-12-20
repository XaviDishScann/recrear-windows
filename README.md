# Recrear para Windows

Recrear como programa nativo de Windows, escrito en Rust (sin Chromium, Electron ni WebView).
**Para usarlo, compilarlo y probarlo en tu equipo: [COMPILAR.md](COMPILAR.md)** (`.\compilar.ps1 -Pruebas`). Ya no se compara con la app
web: la referencia es su propia calidad, que cada cambio tiene que igualar o mejorar (`prueba/linea-base.json`).

- `codigo/nucleo`: el motor que recrea (vectoriza la imagen en formas) y «Precisión máxima»; lectores de PNG, JPG, TIFF
  y PSD.
- `codigo/app`: la ventana (Abrir, Recrear, Editar texto, Estudio, Diferencias, Exportar SVG / PNG / SVG con texto
  editable / paquete .zip). Abre además PDF (con selector de página), SVG, WebP, GIF, BMP e ICO. Usa la GPU para las
  comparaciones de píxeles si pasa su autoprueba contra la CPU.
- `codigo/texto`: el texto editable: lectura con Tesseract y un segundo lector neuronal (PP-OCRv5 en ONNX, Rust puro)
  que arbitran por el dibujo, elección de la tipografía exacta entre 215 familias libres y las instaladas, fondo
  reconstruido y SVG con `<text>` editable.
- `codigo/estudio`: el Estudio, para editar como en Photoshop: elegir el texto entero con un clic y escribir en él, su
  fuente, grosor, tamaño, ancho e interletraje; mover, duplicar, copiar y pegar, recolorear (con cuentagotas) y borrar
  zonas con relleno según el contenido, todo con deshacer.
- `codigo/gpu`: comparaciones de píxeles en la GPU (wgpu), idénticas a la CPU.
- `codigo/lotes`: lectura de datos para lotes (CSV, JSON, Excel) y códigos QR.
- `prueba/`: la prueba real que corre en Windows en cada cambio (GitHub Actions):
  - calidad: mismo SVG con y sin AVX2, y la nota de las formas, el tamaño del SVG y el tiempo frente a la línea base;
  - recreación 1:1 (0 píxeles distintos) pintada por la app y por otro programa (resvg), con los dos motores y en todos
    los formatos;
  - edición de texto real en la ventana (con los datos en una carpeta con «ñ»), instalador y portable de verdad;
  - robustez: 2.800 archivos dañados a propósito sin un solo pánico ni cierre.
- `pruebas/`: los benchmarks de texto (FontAtlas, batería controlada, GDB, VDE, PureDocBench) y sus resultados.
- `traspaso/`: el estado del proyecto y cómo seguirlo.

Cada programa sale en dos versiones: `Recrear.exe` para cualquier PC y `Recrear-avx2.exe` para CPU con AVX2 (Intel desde
2013, AMD desde 2015). Se abre `Recrear.exe`; si la CPU puede, pasa solo a la versión AVX2. El resultado es el mismo bit a
bit en las dos.

Cada vez que se sube un cambio, GitHub compila en un Windows real y deja el instalador y el portable en la pestaña
Actions, dentro del archivo «recrear-windows» de esa ejecución.
