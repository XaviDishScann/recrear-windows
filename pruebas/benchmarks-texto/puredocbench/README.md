# PureDocBench v1.0 (páginas en inglés)

49 páginas en inglés elegidas al azar (semilla 2026, como mucho 6 por dominio), en las tres pistas del benchmark:
clean, digital_degraded y real_degraded (esta última tiene 39 de las 49). Lista: paginas.txt.

Qué se mide: el texto que la app lee de cada página (lectura completa, sonda_detect, binario del 2026-12-19 con la
copia de la página a Skia una sola vez) frente a los bloques de texto de la verdad (sin tablas, fórmulas ni figuras):

- NED: distancia de edición normalizada sobre el texto entero, sin espacios (la de PureDocBench; menos es mejor).
  «ned» toma las líneas en el orden en que la app las da (de arriba abajo); «ned_xy» las ordena por columnas con
  cortes XY, que es el orden de lectura de una página a varias columnas.
- F1 de trigramas de letras: cuánto del texto se lee, sin importar el orden.

## clean (49 páginas)

| medida | media | mediana |
|---|---|---|
| F1 de trigramas | 87,5 % | 91,4 % |
| NED (orden de columnas) | 0,254 | 0,206 |
| NED (orden de la app) | 0,379 | |

Las peores, y por qué:
- business_plan_024: la verdad de esa página trae descripciones («Executive summary bullets»), no el texto.
- tax_document_004: la página está casi toda en chino (la app lee inglés y español; el chino es para más adelante).
- architecture_diagram_014, slides_009, hotel_booking_009: diagramas y diapositivas con texto suelto y en recuadros.

La portada del NYT (newspaper_012, 4725×14844 px, 70 Mpx) se lee entera: NED 0,040 y F1 96 %. Antes del arreglo de
la copia a Skia se quedaba horas en esa página.

## Las tres pistas

| pista | páginas | F1 trigramas media / mediana | NED orden de columnas media / mediana |
|---|---|---|---|
| clean | 49 | 87,5 % / 91,4 % | 0,254 / 0,206 |
| digital_degraded (ruido, desenfoque, compresión) | 49 | 78,3 % / 87,9 % | 0,333 / 0,309 |
| real_degraded (fotos de pantallas, fotocopias con el móvil, papel arrugado) | 39 | 66,5 % / 72,5 % | 0,428 / 0,392 |

En real_degraded fallan sobre todo las fotos de una pantalla y las fotocopias torcidas o arrugadas: la página no está
plana ni recta y el lector trabaja sobre la foto tal cual (sin enderezar ni aplanar la página). Datos por página en
resultado_3_pistas.json.

Medir: python3 pdb_medir.py DIR (con una carpeta por pista dentro y los .txt de sonda_detect). Necesita rapidfuzz.
