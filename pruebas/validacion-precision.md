# Precisión de Recrear para Windows hasta 7fc873b

Para la candidata 0.6.0 RC 1, consulta el [informe actualizado](precision-adaptativa/).

Corte del 21 de diciembre de 2026, rama `mejoras/precision-estudio`. La [auditoría de arquitectura](auditoria-arquitectura.md) describe el punto de partida `0901855`. Este informe distingue las pruebas de cada componente de las que pasan por la interfaz. Cada enlace documenta su versión, datos, criterio y forma de repetición. Las muestras se solapan y no hay una nota global.

## Límites de la edición

La [prueba más exigente de tablas](benchmarks-texto/fase2/estres-documentos/) encontró las 80 celdas, leyó 60 textos y acertó 41 familias. Logró la sustitución literal en 3 de 4 hojas. **Ninguna de las cuatro** superó la prueba visual. Esta exige reducir al menos a la mitad el error RGB tanto en la celda como en los píxeles que debían cambiar, sin alteraciones exteriores de 16 niveles o más. La referencia dibuja la hoja completa por separado con el valor nuevo. En el peor caso, el lector agregó un punto y la edición afectó a tres píxeles exteriores. Las salidas se reprodujeron con y sin la nueva separación de celdas.

El separador sí resolvió dos importes omitidos en dos imágenes de desarrollo, con acierto conjunto de 38 a 41 sobre 46. Las imágenes se escogieron por ese fallo. Su mejora no se extrapola a la reserva.

## Medidas independientes

| Operación y evidencia | Resultado en esta muestra | Qué queda fuera |
|---|---|---|
| [Recrear antes de editar](precision-1a1/) | 50/50 ejecuciones de 25 entradas. Cero diferencias en el lienzo y al rasterizar el SVG con resvg, 25.537.394 píxeles por vía | La referencia es la imagen decodificada sobre blanco. Las formas del motor fiel sin la corrección coincidieron en el 82,78 % ponderado |
| [Inspeccionar, alinear y distribuir](fase-7/interfaz/) | 336 píxeles de pantalla cotejados con la referencia de la lupa. Selección y deshacer con eventos simulados | Linux con Vulkan por software. Faltan monitores físicos y escalas de Windows en equipos de destino |
| [Ancho de texto y clic](fase-7/precision-estudio/) | 18 → 90/90 escenas exactas y 2.088 → 2.268/2.268 posiciones de inserción correctas | La prueba de ancho comparte motor de dibujo con el editor |
| [Buscar una fuente local](benchmarks-texto/abierto/) | Con transcripción y familia disponible, 70 → 76/76 estilos en 19 escrituras y 11 → 24/24 en frases de reserva | No se midió un catálogo comercial privado ni el OCR en esta prueba |
| [Contrastar dos líneas](benchmarks-texto/contraste/) | En el panel, 10 empates en 12 líneas de Asia oriental. Con una segunda línea, 12/12 pares correctos | En el ensayo separado de exclusión de la familia, con glifos añadidos, hubo 4/12 falsas aceptaciones según el umbral experimental |
| [Cifras desde la imagen](benchmarks-texto/fase2/CIFRAS.md) | 309 → 508/588 familias y 265 → 473/588 coincidencias conjuntas de texto, familia, peso, cursiva y cuerpo con menos del 5 % de error | Doce páginas reservadas en PNG y en JPEG. Se aisló el voto tipográfico con la misma pila de lectura. No son 588 páginas independientes |
| [Borrar y reconstruir](relleno-dificil/) | 31.464/31.464 píxeles exactos en 18 zonas estructuradas. En diez fondos difíciles, 45,20 → 60,81 % sin MI-GAN y 0,19 → 50,15 % con MI-GAN | En 12 máscaras irregulares sobre dos fotos, MI-GAN obtuvo 14/32.032 píxeles exactos y un error medio de 20,32/255. Se conservaron los 410.336 píxeles exteriores |

## Prueba desde la ventana

En la [prueba de integración](../codigo/app/tests/texto.rs), cambiar la fecha de la factura de 2025 a 2026 afectó a 1.007 de los 2.174.960 píxeles. Ningún cambio salió de la caja ampliada una altura de línea por lado. Se redibuja la caja de texto completa. Convertir todo el documento en texto modificaba 44.537 píxeles. Ahora se realiza la conversión en una copia al exportar y se verifica que el PNG posterior siga siendo idéntico al resultado local de la edición.

El XML exportado contenía 40 nodos de texto para 40 cajas. Al rasterizarlo con resvg, el 99,710 % de los píxeles se mantuvo a ±16 niveles de la vista convertida a texto. Es una comparación con tolerancia. El lote generó tres SVG y tres PNG sin cambios exteriores en los PNG. Se probaron también dos páginas de PDF con lectura directa, la edición de una coordenada, la parada del afinado y la activación de PP-OCRv5 y MI-GAN.

El [cliente de identificación externa](../codigo/app/src/identificar.rs) se probó contra un servidor simulado. Requiere confirmar el recorte, clave y acceso al servicio. No se hizo ninguna consulta con documentos a terceros. La prueba no acredita la tasa real del proveedor. En modo local, `RECREAR_SIN_RED=1` impide las consultas externas del identificador.

## Tiempo y consistencia

En [Afinar contorno](rendimiento/) se compararon 12 ejecuciones alternadas, 60 rondas con cuatro trabajadores. La mediana del tiempo en el último 20 % de las tandas disminuyó un 16,9 % en microcontornos, 51,8 % en el castillo y 73,6 % en la casa. Las huellas de las salidas SVG y del lienzo antes de la corrección coincidieron al final de las ejecuciones. La ocupación media durante los finales fue de 2,44, 2,77 y 1,53 núcleos de cuatro, respectivamente. Con compilaciones simultáneas el ensayo de microcontornos fue más lento en la rama. No se garantiza ocupación continua ni aceleración en otros equipos.

La validación local usó Linux x86-64 y Rust 1.100.1. Se verificaron las 21 pruebas unitarias de la aplicación, las cinco de integración de texto, seis del núcleo de precisión y 24 del módulo de texto con dos omitidas por su configuración. El control de coherencia de 14 imágenes cotejó 160 estados del repintado parcial con el completo, sin diferencias entre ambos. Los nueve controles de integridad y los nueve del evaluador de tablas también pasaron. La validación de Windows, el instalador y la GPU física son pruebas separadas. El estado de las compilaciones se consulta en [GitHub Actions](https://github.com/XaviDishScann/recrear-windows/actions).
