# Recrear para Windows

[Descargar Recrear para Windows x64](https://github.com/XaviDishScann/recrear-windows/releases)

Usa **Recrear-instalador.exe** para instalar la aplicación en tu cuenta de Windows. También puedes descomprimir **Recrear-portable.zip** en una carpeta con permisos de escritura y abrir **Recrear.exe**. Mantén juntos los archivos del paquete. La versión 0.6.0-rc.2 es una candidata sin firma digital.

## Trabajar con imágenes y documentos

1. Abre una imagen, un SVG o una página de un PDF. En el menú **PDF y SVG** puedes ajustar la resolución de lectura.
2. Pulsa **Recrear** para vectorizar. En **Estudio** puedes seleccionar, alinear y distribuir piezas, editar texto y comparar el resultado con el original. Pulsa **L** para abrir la lupa y **F** para fijar el punto de comparación.
3. Exporta a PNG, SVG o SVG con texto editable. Guarda el resultado en un archivo separado para conservar el original.

## Identificar una fuente

Selecciona una línea en **Identificar fuente**, revisa la transcripción y elige **Medir ajuste local**. Si varias familias coinciden, contrasta otra línea del mismo estilo o añade una carpeta con tus fuentes TTF, OTF o TTC. El error de ajuste mide diferencias entre los glifos. Una coincidencia visual por sí sola no demuestra la identidad de la fuente.

La consulta opcional a WhatFontIs envía el recorte y la clave al confirmar la búsqueda. Puedes introducir la clave en el panel o usar la variable de entorno `RECREAR_WHATFONTIS_KEY`. Para desactivar las consultas y enlaces externos del identificador, inicia la aplicación con `RECREAR_SIN_RED=1`.

## Taller opcional

La aplicación principal incluye fuentes y lectores de texto para español e inglés. Los módulos adicionales requieren Python 3.12 x64 con Tcl/Tk, conexión durante la preparación y varios GB libres.

En Inicio, abre **Recrear - Preparar Taller**. En la edición portable, ejecuta `.\herramientas\instalar_taller.ps1` en PowerShell desde la carpeta descomprimida. Añade `-CatalogoAmpliado` para descargar más fuentes.

Los accesos **Taller local**, **Lectura de PDF**, **Páginas históricas** y **Palabras impresas** quedan junto a Recrear.exe. El entorno y los modelos adicionales se guardan en `salida`. El desinstalador conserva esa carpeta.

[Compilar y empaquetar desde el código fuente](COMPILAR.md)
