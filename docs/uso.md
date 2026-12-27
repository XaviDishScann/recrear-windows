# Guía de Recrear

[Inicio](../README.md) · [Compilar](../COMPILAR.md) · [Pruebas y métricas](validacion.md)

## El lienzo

Abre un archivo con **Ctrl + O**. Al arrastrar otra imagen sobre un documento abierto, se añade como capa. En la lista de la derecha puedes cambiar su orden, bloquearla, ocultarla o duplicarla. En **Propiedades** encontrarás los controles del elemento seleccionado.

| Tecla | Función |
| --- | --- |
| `Ctrl + K` | Buscar herramientas, incluido el editor de textos y la revisión avanzada de capas |
| `V` / `H` | Seleccionar o desplazar la vista |
| `T` / `P` | Añadir texto o dibujar con la pluma |
| `M` / `G` | Crear un motivo o una curva ornamental |
| `Mayús + G` | Ajustar una curva a la imagen seleccionada |
| `B` | Retocar la foto seleccionada |
| `C` | Activar o desactivar el divisor de comparación |
| `0` / `1` | Encajar en pantalla o mostrar a tamaño de píxel |
| `Ctrl + Z` / `Ctrl + Y` | Deshacer o rehacer |
| `Ctrl + S` / `Ctrl + Mayús + S` | Guardar el proyecto o guardar una copia |
| `Ctrl + E` | Exportar la composición |

Pulsa **F** para ocultar los paneles y **Esc** para recuperarlos. El lienzo admite hasta 64 capas y 24 megapíxeles. El visor puede reducir la previsualización. La exportación se calcula a partir de la escena.

## Texto y fuentes

Con una imagen seleccionada, pulsa **Leer texto**. Revisa la transcripción antes de comparar las letras. Para afinar una línea de texto existente, abre **Analizar objetos y tipografía** desde el buscador de comandos.

- **Peso variable.** En las familias que exponen un eje de peso puedes elegir un valor intermedio dentro de su rango. En otras fuentes, el editor puede ajustar el contorno de manera sintética. Comprueba los espacios interiores y la anchura de las letras.
- **Ajuste local.** Recrear compara la tinta estimada con la forma que dibuja la fuente antes de afinar el espaciado. Prueba con una segunda línea que tenga caracteres distintos si dos familias empatan.
- **Muestras públicas.** La fracción junto al porcentaje indica cuántos caracteres diferentes pudieron compararse. Una puntuación alta sobre pocas letras permite varias interpretaciones.

El porcentaje de similitud tipográfica y el contador de píxeles distintos miden cosas diferentes. En Estudio, el contador incluye cada posición del lienzo donde cambie al menos un canal RGB, incluso en un solo nivel. [Más sobre las métricas](validacion.md).

## Editar texto sin redibujar

Abre el PNG, JPG o JPEG original. Pulsa **Ctrl + K** y elige **Editar texto sin redibujar**. Arrastra un primer recuadro alrededor del texto con un margen de fondo. Dentro de él, mantén **Mayús** y arrastra un segundo recuadro ajustado al texto original, incluidos sus bordes suaves. Recrear reemplaza todo lo que quede dentro del segundo recuadro: deja fuera líneas, adornos y otros detalles que quieras conservar. Escribe la sustitución y pulsa **Revisar cambio**. La copia se guarda en un nombre nuevo con **Exportar PNG verificado**. El archivo fuente no se toca.

El modo reemplaza texto sobre fondos opacos uniformes o con degradado lineal. Recrear ajusta ambos modelos al borde y se abstiene si ninguno encaja. La vista previa indica el método elegido. Es una selección manual: todavía no detecta ni ajusta automáticamente el texto, no reconstruye fondos complejos y no guarda la sesión de esta herramienta dentro del proyecto. Cierra el modo y ábrelo con la copia si quieres editar otra zona.

El guardado comprueba todas las muestras de color y alfa fuera del rectángulo; además reabre el PNG antes de publicarlo. Conserva 8/16 bits de PNG y los bloques compatibles de color y resolución del PNG; expandir paletas de menor profundidad no cambia colores representados, pero cambia su codificación. En JPEG la referencia es el píxel decodificado sin conversión de perfil, no el flujo comprimido. No se trasladan EXIF, miniaturas ni descripciones; se rechazan animaciones, orientaciones no triviales y algunos bloques de color incompatibles. La vista previa no es una prueba de color gestionada. Límite: 12 megapíxeles. Guarda en una carpeta local que admita enlaces físicos, por ejemplo, en NTFS. Si el destino está en exFAT o FAT32, deja abierta la vista previa y vuelve a exportar a una carpeta compatible; cambiar de nombre dentro de la misma unidad no resuelve esa limitación. Recrear no sobrescribe una copia existente.

## Curvas ornamentales

Pulsa **G** y elige un motivo. Ajusta los giros, la dirección, la proporción de los radios, el ángulo, el grosor y el color. Para recuperar una curva desde una imagen usa **Mayús + G** con la capa de imagen seleccionada.

![Curva de seis pétalos, parámetros y referencia original oculta en Recrear](img/curva.png)

El ajuste trabaja sobre una curva aislada de dos armónicos con simetría de rotación. Usa una referencia completa y un fondo liso o transparente. El panel muestra el F1 inicial de la tinta y del borde antes de editar. Las fórmulas se expresan en coordenadas locales de la capa.

## Capas y revisión

Usa **Separar objetos** para elegir el método según la imagen. La revisión avanzada permite inspeccionar los contornos y ajustar las zonas de contacto. La coincidencia del conjunto puede ser exacta aunque algunas fronteras estén mal asignadas.

Guarda como `.recrear` para conservar los elementos editables, la imagen original y el historial disponible. Al abrir un proyecto antiguo, guarda primero una copia. El menú del documento permite recuperar sesiones. Los módulos especializados tienen su propio historial hasta que incorporas el resultado al lienzo.

## Formatos de salida

| Formato | Qué conserva en el lienzo principal |
| --- | --- |
| `.recrear` | Proyecto editable con sus capas y parámetros |
| PNG | Apariencia de la composición y transparencia |
| SVG | Trazados vectoriales y letras convertidas a curvas. Omite las fotos y los efectos de imagen |
| PDF | Una página con la composición rasterizada a 300 ppp |
| PSD | Capas de píxeles. Con ciertas fusiones se incluye una composición visible y se ocultan las capas individuales |

En el editor especializado hay opciones adicionales para PDF y SVG nativos. Reabre la copia exportada para comprobar su aspecto en el visor de destino.

## Catálogos y zonas de edición

En **Estudio → Catálogo** vincula columnas de CSV, XLSX o JSON a cajas de texto, o utiliza expresiones como `{{Obra}}`. Prueba **Ejemplos/Catalogo.csv** con la primera caja vinculada a Obra y la segunda a Precio. Puedes revisar cada fila, corregir datos y generar SVG y PNG sin modificar la tabla de origen. Para propagar una tipografía, selecciona un texto, busca estilos repetidos y confirma los destinos. Deshacer revierte el grupo.

En **Directo**, vincula los textos nativos admitidos a columnas para generar copias PDF o SVG conservando el resto del documento. Revisa las alertas de cifras dudosas antes de exportar.

En **Estudio → Zonas** elige **Proteger** o **Autorizar** y arrastra un rectángulo. La protección avisa de cambios y tiene prioridad sobre el permiso. **Quitar última** elimina la última zona manual. Al ocultar el panel se conservan las zonas en esa sesión.

**Incluir objetos editados** suma automáticamente las cajas de origen y destino de cada objeto modificado. Al mover texto, el espacio entre ambas queda fuera del permiso. Para revisar solo contra los permisos dibujados a mano, desactiva esta opción. **Ver cambio** centra el primer píxel protegido afectado o el primero fuera de zona.

## Taller opcional

La aplicación principal incluye fuentes y lectores de texto para español e inglés. Los módulos adicionales requieren Python 3.12 x64 con Tcl/Tk, conexión durante la preparación y varios GB libres.

En Inicio, abre **Recrear - Preparar Taller**. En la edición portable, ejecuta `.\herramientas\instalar_taller.ps1` en PowerShell desde la carpeta descomprimida. Añade `-CatalogoAmpliado` para descargar más fuentes.

Los accesos **Taller local**, **Lectura de PDF**, **Páginas históricas** y **Palabras impresas** quedan junto a Recrear.exe. El entorno y los modelos adicionales se guardan en `salida`. El desinstalador conserva esa carpeta.

## Privacidad y créditos

Los archivos `.recrear` pueden contener la imagen original, texto y estados anteriores, incluso de capas ocultas. Para compartir solo el resultado visible, revisa la exportación en un visor independiente.

La consulta a [WhatFontIs](https://www.whatfontis.com/API-identify-fonts-from-image.html) requiere confirmación. El servicio recibe el recorte y la clave introducida en el panel o en `RECREAR_WHATFONTIS_KEY`. Usa `$env:RECREAR_SIN_RED = '1'` en PowerShell antes de abrir la aplicación para desactivar consultas externas desde el editor.

- [Fuentes variables y licencias OFL](../codigo/app/variables) · [Inter](../codigo/app/fuentes/LICENCIA-Inter.txt).
- [Recursos de OpenMoji](../codigo/app/comprobar/LICENCIA-OpenMoji.txt).
- [Rosa de seis pétalos](https://commons.wikimedia.org/wiki/File:Rose_curve_3by2.svg) de Opensofias, publicada bajo CC0 1.0. [Abrir el PNG de ejemplo](ejemplos/Rosa.png).
