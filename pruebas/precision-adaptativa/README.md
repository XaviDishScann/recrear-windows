# Recrear 0.6.0 RC 1 · Informe de precisión

El resultado depende de qué se compara. Se distinguen cuatro referencias independientes. La imagen que abrió el programa, el diseño anterior a la compresión, el fondo antes de taparlo y el diseño después de sustituir el texto. Una copia exacta de la primera no prueba que se conozcan las otras tres. Se conservan los registros por caso, los métodos de generación y las pruebas negativas.

## Resultados por tarea

| Prueba | Resultado observado | Alcance |
|---|---|---|
| [Lienzo, PNG y SVG](formatos/) | 0 diferencias sobre 3.465.000 píxeles por vía en diez ejecuciones | Con corrección, frente a la imagen abierta antes de editar |
| [Apertura PDF y SVG](formatos/) | A 1050 × 150 y 8×, PDF 99,29 % y SVG 99,53 % con tolerancia de ocho niveles por canal. Exactos 89,78 % y 91,93 % | Referencia de área independiente. A 2100 × 300 se usó 4× |
| [Compresión JPEG](formatos/) | Calidad 27 a tamaño simple, 38,22 % dentro de ocho niveles y 0,50 % exacto | Frente al original sin comprimir. Las 12 parejas JPG y JPEG con los mismos bytes dieron idénticos píxeles |
| [Identificación local](fuentes/) | En reserva, 56/56 familias, pesos y estilos correctos. Con cuerpo y espaciados dentro de tolerancia, 19/56 → 51/56 | Texto conocido, 15 familias disponibles. Se mide una línea por caso |
| [Familia ausente](fuentes/ausentes/) | Se retira por completo la familia verdadera en cada consulta. 52/56 recibieron otra candidata y 18/56 también una medida | Un error bajo tampoco demuestra identidad. El aviso sobre 0,05 es orientativo y se eligió después de medir este grupo |
| [Lectura de cifras](lectura/) | Panel de 80 celdas, texto 62 → 78 y familia 44 → 79. En reserva, 67/77 textos PNG y 68/77 JPEG | 215 familias sin fuentes del sistema. Reserva con tract 0.21.21. Panel repetido con 0.22.7 |
| [Sustitución de texto](edicion/) | En 192 cambios reservados con geometría conocida se redujo un 42,84 % el error RGB acumulado. 136 mejoras, 54 empates y dos regresiones | Ninguna sustitución fue idéntica píxel a píxel. La evaluación desde la imagen se detalla aparte |
| [Edición desde la imagen](edicion/) | 160/160 celdas, texto 124 → 145 y familia 56 → 115. Con la sustitución y la verificación visual completas, 1/8 → 5/8 hojas. Cero exactas píxel a píxel | Sesión con 453 familias. En las cuatro hojas de reserva se aprobaron dos. Sin MI-GAN en ambas versiones el error RGB en las celdas cayó 45,54 % |
| [Relleno de zonas ocultas](relleno/) | Con MI-GAN, 17.487 → 56.802 píxeles exactos de 84.180 en reserva. Sin red neuronal, 37.661 → 57.911 | Las 16 zonas de estructura repetible quedaron exactas. Ningún cambio exterior. No se conoce la textura original de una zona totalmente oculta |
| [Afinado AVX2](cpu/) | Microcontornos, mediana de 16,77 → 15,09 s y de 4,55 → 4,06 s en los tramos finales | Cuatro trabajadores en Linux compartido. Misma geometría. La ocupación media de los finales pasó de 2,40 a 2,41 hilos equivalentes |
| [CPU y GPU](gpu/) | Prueba de igualdad de resultados y calibración por operación | GPU emulada en Linux. Pendiente medir aceleradores físicos |

Los porcentajes de tolerancia se calculan sobre los píxeles de cada entrada. Los aciertos tipográficos se cuentan por muestra. No se combinan los dos denominadores. Las 56 líneas de tipografía exigen un error máximo de 0,25 px en el cuerpo, 0,10 px entre letras y 0,125 px adicionales entre palabras. El aviso de posible ausencia es exploratorio. Harían falta otros recortes con y sin su familia antes de estimar cuánto se puede confiar en ese aviso.

## Fuentes públicas y comerciales

1. En PDF se buscan las fuentes declaradas y la información de texto disponible. En otros formatos se parte de los píxeles. Los trazados y las capturas pueden haber perdido tanto el nombre como las métricas originales.
2. En Estudio se compara la transcripción de una línea con el catálogo local, incluidas las fuentes de Windows cuando está cargado el lector. También se puede abrir una carpeta de TTF, OTF y TTC sin instalar sus archivos. Se incorporan familias nuevas y se evita incrustarlas al exportar. Para una fuente ausente en el ordenador de destino hay que disponer allí de la fuente correspondiente.
3. Conviene añadir una segunda línea del mismo estilo con glifos distintos cuando la primera produce un empate. La ventana propone caracteres que ayudan a separar los finalistas. Se permite aplicar el cuerpo y los espaciados de la primera muestra. Una línea demasiado breve puede no aportar evidencia suficiente. Un peso declarado en una cara de la fuente y el [eje continuo wght de OpenType](https://learn.microsoft.com/typography/opentype/spec/dvaraxistag_wght) son cosas diferentes. El comparador actual compara caras disponibles.
4. Para ampliar la búsqueda, [WhatFontIs](https://www.whatfontis.com/API-identify-fonts-from-image.html) ofrece hasta 20 candidatas por consulta. La integración solicita modo pro, incluye familias comerciales y exige clave y confirmación de cada recorte. El proveedor pide [contacto para uso comercial](https://www.whatfontis.com/contact-api.html). Las pruebas de protocolo usan un servidor local simulado. No se compró una licencia ni se enviaron recortes reales a terceros.
5. [WhatTheFont](https://www.myfonts.com/pages/whatthefont), [Adobe Fonts](https://helpx.adobe.com/fonts/web/getting-and-using-fonts/visual-search-adobe-fonts.html) y [Matcherator](https://www.fontsquirrel.com/matcherator) son rutas manuales. Tras obtener la fuente con autorización se puede cargar y repetir la comparación local. Una coincidencia visual también puede corresponder a una copia con otro nombre o a glifos idénticos entre familias. Ningún catálogo consultado aporta una prueba de cobertura universal.

## Historial y reproducción

La [auditoría inicial](../auditoria-arquitectura.md) identifica los componentes. Las [mediciones anteriores](../validacion-precision.md) permiten distinguir las primeras mejoras de las de esta candidata. Cada directorio enlazado contiene sus condiciones de prueba. El [flujo de Windows](../../.github/workflows/windows.yml) valida la aplicación, Estudio, el instalador y el portable. La publicación de esta versión requiere además el resultado satisfactorio del [flujo de GPU](../../.github/workflows/gpu-windows.yml) para el mismo commit de main.
