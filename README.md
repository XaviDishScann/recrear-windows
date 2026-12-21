# Recrear para Windows

Recrear como programa nativo de Windows, escrito en Rust (sin Chromium, Electron ni WebView).
**Para usarlo, compilarlo y probarlo en tu equipo: [COMPILAR.md](COMPILAR.md)** (`.\compilar.ps1 -Pruebas`). Ya no se compara con la app
web: la referencia es su propia calidad, que cada cambio tiene que igualar o mejorar (`prueba/linea-base.json`).

## Precisión y edición · 0.6.0 RC 1

**[Resultados de la candidata, pruebas y límites](pruebas/precision-adaptativa/)**

En el menú **•••**, elige **PDF y SVG** para dibujar a 1×, 2×, 4× u 8× y reducir al tamaño final por área. Al abrir un documento grande, Recrear limita el factor según la memoria disponible y el tamaño de la página. **Comprobar este equipo** muestra el perfil del equipo. **Afinar contornos** indica carga de CPU y tandas por segundo.

### Mediciones anteriores

[Resultados medidos y límites](pruebas/validacion-precision.md) · [Identificación con dos líneas](pruebas/benchmarks-texto/contraste/) · [Edición de tablas difíciles](pruebas/benchmarks-texto/fase2/estres-documentos/)

El historial de trabajo reúne [la auditoría](pruebas/auditoria-arquitectura.md), las [pruebas de edición](pruebas/fase-7/precision-estudio/), el [control del lienzo y de resvg](pruebas/precision-1a1/), la [medición del tramo final de AVX2](pruebas/rendimiento/) y el [borrado con fondo oculto](pruebas/relleno-dificil/). Las tasas de coincidencia de formas, los píxeles corregidos, el ajuste de tipografía y la reconstrucción de lo tapado se evalúan por separado.

En **Estudio**, selecciona piezas o texto para alinearlos respecto a la selección o al lienzo. Distribuye por huecos o centros. **L** abre la lupa y **F** fija el punto de comparación. Elige 4×, 8× o 16× para inspeccionar el original, el resultado y la diferencia RGBA.

### Identificar una fuente

1. Selecciona una caja o dibuja un recorte de una sola línea en **Identificar fuente**. Si es un PDF, el panel muestra los nombres declarados en esa página cuando se pueden extraer.
2. Abre **Comparar con fuentes locales**, comprueba la transcripción y pulsa **Medir ajuste local**. Se comparan las formas de los glifos. El error relativo de tinta no representa una probabilidad. Puedes contrastar otra línea del mismo estilo para resolver un empate y aplicar la familia, el peso y la cursiva con deshacer. Activa **Aplicar también tamaño y espaciado** para usar las medidas de la primera muestra si hay suficiente información. **Palabras** ajusta la separación adicional en píxeles. **Añadir carpeta** compara familias TTF, OTF y TTC propias sin instalar ni adjuntar los archivos al SVG.
3. Si falta una fuente, usa las búsquedas manuales o la API de [WhatFontIs](https://www.whatfontis.com/). La [API](https://www.whatfontis.com/API-identify-fonts-from-image.html) requiere una clave, escrita en el panel o disponible mediante `RECREAR_WHATFONTIS_KEY`. La app solo envía el PNG mostrado y la clave al confirmar cada consulta. La búsqueda incluye familias comerciales. La compra y la instalación quedan fuera de la aplicación. Para uso empresarial, [consulta las condiciones del proveedor](https://www.whatfontis.com/contact-api.html).
4. Con `RECREAR_SIN_RED=1` antes de abrir la aplicación se desactivan las consultas y los enlaces externos del identificador. El procesamiento local, la comparación, la copia y el guardado del recorte siguen disponibles. No introduzcas claves en el repositorio ni envíes material confidencial.

El [banco de fuentes](pruebas/benchmarks-texto/abierto/) trabaja con fuentes locales, comerciales o libres, sin redistribuir los archivos. La [prueba de cifras](pruebas/benchmarks-texto/fase2/CIFRAS.md) incluye las líneas de referencia que el lector no detecta.

## Arquitectura

- `codigo/nucleo`: el motor que recrea (vectoriza la imagen en formas) y «Precisión máxima»; lectores de PNG, JPG, TIFF
  y PSD.
- `codigo/app`: la ventana (Abrir, Recrear, Editar texto, Estudio, Diferencias, Exportar SVG / PNG / SVG con texto
  editable / paquete .zip). Abre además PDF (con selector de página), SVG, WebP, GIF, BMP e ICO. Usa la GPU para las
  comparaciones de píxeles si pasa su autoprueba contra la CPU.
- `codigo/texto`: el texto editable: lectura con Tesseract y un segundo lector neuronal (PP-OCRv5 en ONNX, Rust puro)
  que arbitran por el dibujo, comparación del dibujo con 215 familias libres y las instaladas, fondo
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
