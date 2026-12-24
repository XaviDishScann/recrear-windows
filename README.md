# Recrear

[![Compilación de Windows](https://github.com/XaviDishScann/recrear-windows/actions/workflows/windows.yml/badge.svg?branch=main)](https://github.com/XaviDishScann/recrear-windows/actions/workflows/windows.yml)

**Editor de imágenes y documentos por capas para Windows x64.** Abre una imagen, recupera texto y formas editables, y compara cada cambio con el original sin salir del lienzo.

[Descargas](https://github.com/XaviDishScann/recrear-windows/releases) · [Guía de uso](docs/uso.md) · [Compilación](COMPILAR.md) · [Validación](docs/validacion.md)

![Comparación del original con una edición de cuatro capas en Recrear](docs/img/editor.png)

## Primeros pasos

1. Descarga el instalador o extrae el ZIP completo y abre **Recrear.exe**. Conserva las carpetas de recursos junto al ejecutable.
2. Abre una imagen, un SVG o una página de PDF. Pulsa **Ctrl + K** para buscar una herramienta.
3. Pulsa **C** para comparar. Arrastra el divisor y amplía la zona que quieras revisar con la rueda.
4. Guarda en **`.recrear`** para seguir editando. Usa **Ctrl + E** para exportar una copia.

La rama `main` contiene la versión **0.8.0-dev.2** en desarrollo. Las [versiones publicadas](https://github.com/XaviDishScann/recrear-windows/releases) tienen su propia numeración. Para probar el editor de esta captura utiliza la [compilación desde el código fuente](COMPILAR.md).

## Herramientas

| Área | Qué puedes hacer |
| --- | --- |
| Capas | Separar regiones, revisar sus límites, reorganizar elementos y ajustar su apariencia. |
| Tipografía | Leer texto, comparar fuentes locales y cambiar el peso, el tamaño y el espaciado. |
| Dibujo | Trazar curvas Bézier y crear ornamentos paramétricos con controles de giro, radio y grosor. |
| Inspección | Revisar los colores, ampliar detalles y distinguir el parecido de las letras de la coincidencia exacta de píxeles. |
| Exportación | Crear PNG, SVG, PDF o PSD según el tipo de edición. [Qué conserva cada formato](docs/uso.md#formatos-de-salida). |

## Prueba una curva editable

Abre [Rosa.png](docs/ejemplos/Rosa.png), selecciona la imagen y pulsa **Mayús + G**. Si el motivo admite el ajuste, Recrear conserva la referencia y añade la curva en otra capa. En **Centro y ecuación** puedes copiar las fórmulas. [Cómo se mide el resultado](docs/validacion.md#curvas-ornamentales).

## Desarrollo

La aplicación está escrita en Rust. Usa egui para la interfaz y Skia y resvg para el dibujo. Hay herramientas opcionales en Python. La [guía de compilación](COMPILAR.md) detalla los requisitos y la preparación de cada módulo.

| Directorio | Contenido |
| --- | --- |
| [codigo/app](codigo/app) | Aplicación, lienzo, lectura de proyectos y exportación |
| [codigo/nucleo](codigo/nucleo) · [codigo/estudio](codigo/estudio) | Vectorización y edición de escenas |
| [codigo/texto](codigo/texto) · [codigo/lotes](codigo/lotes) · [codigo/gpu](codigo/gpu) | Tipografía, procesamiento por lotes y aceleración |
| [codigo/solapes](codigo/solapes) · [herramientas/fases](herramientas/fases) | Motores opcionales de separación y análisis óptico |
| [herramientas](herramientas) · [codigo/instalador](codigo/instalador) | Preparación de recursos, comprobaciones y empaquetado |

## Privacidad y recursos

La búsqueda de fuentes en WhatFontIs es opcional. Al confirmar la consulta se envían el recorte y la clave al servicio. Para trabajar sin consultas externas, inicia la aplicación con `RECREAR_SIN_RED=1`. Consulta la [guía de privacidad y créditos](docs/uso.md#privacidad-y-créditos) antes de compartir un proyecto.
