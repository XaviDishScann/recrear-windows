# Fase 2 de benchmarks de texto: BOE-ES y LICA

Pedida por Xavi el 20-12-2026 («Empezar fase 2»). Dos pruebas reales con la verdad sacada del propio documento, cada
una sobre lo que hace la app de verdad (`prueba_fontatlas` con `RECREAR_COMO_APP`: leer la página, elegir y afinar la
fuente de cada línea y armonizar el documento, como «Editar texto»):

| Prueba | Qué mide | Datos | Licencia de los datos |
|---|---|---|---|
| BOE-ES | documentos administrativos españoles: texto, familia (Arimo), grosor, cursiva, cuerpo, escala horizontal y sitio de cada línea, frente al PDF | 68 disposiciones del BOE (secciones I y III, 1-10 a 18-12-2026), 122 páginas a 200 ppp, en dos pistas: «limpia» y «digital» (desenfoque, ruido, JPEG, leve giro y luz desigual, con semilla fija) | Fuente de los datos: Agencia Estatal Boletín Oficial del Estado (reutilización con cita de la fuente) |
| LICA | diseños gráficos reales (publicaciones, presentaciones, carteles, tarjetas, menús…): familia, grosor, cursiva, cuerpo, interletraje y color de cada texto | lica-world/LICA `3df3ccf5`, 1.148 diseños de 459 plantillas; 60 + 60 plantillas | CC BY 4.0 |

**Nada de estos datos se sube al repositorio ni va dentro de la app**: solo los scripts y las cifras. Los datos son solo
datos: se leen, nunca se ejecutan. Del BOE se evita la sección II (nombres de personas). Entrenamiento y reserva se
miden por separado (BOE: días pares / impares del boletín; LICA: por plantilla) y solo se afina mirando entrenamiento.

La [batería de cifras](CIFRAS.md) mide por separado la identificación con texto y cajas conocidos y la lectura completa de celdas desde la imagen.

## Cómo se repite

```
python3 -I boe_bajar.py SALIDA_BOE --desde 2026-10-01 --hasta 2026-12-18     # sumarios de la API del BOE y sus PDF
python3 -I boe_preparar.py SALIDA_BOE SALIDA_M --paginas 2                     # páginas a 200 ppp, dos pistas y la verdad
python3 -I lica_preparar.py LICA SALIDA_LICA --n 60                            # 60 plantillas de cada parte
RECREAR_COMO_APP=1 prueba_fontatlas FUENTES TESSDATA SALIDA_M res.jsonl         # igual con SALIDA_LICA
python3 -I boe_medir.py SALIDA_M/muestra.json res.jsonl
python3 -I lica_medir.py SALIDA_LICA/muestra.json res.jsonl --catalogo FUENTES
```

`sonda_elegir` muestra, para una línea, lo que dibuja cada fuente candidata (y con `SONDA_ESPACIOS`, `SONDA_TRAMOS` o
`SONDA_ESCALA_CON` los espacios de más, los tramos de estilo o la escala horizontal); `RECREAR_DEPURA_TIEMPOS` da el
tiempo de cada paso.

## Lo que enseñó el BOE (y se arregló)

Cada fallo se miró en páginas de entrenamiento con la sonda hasta dar con su causa:

- **Letras confundidas en líneas largas** («o→O», «la→Ia», «escritura→Escritura»): se comparaba la línea entera
  dibujada otra vez, y en una línea larga con algo de desfase ganaban las letras más anchas. Ahora cada letra se
  prueba en su sitio (las demás quietas, medida alrededor de ella). La l y la I, iguales en Arial/Arimo, las decide la
  palabra cuando el dibujo no lo hace (números romanos, mayúsculas, «El», «I.» de un apartado).
- **La fuente leída en desventaja**: se afinaba solo desde la colocación de la lectura, y si esta estaba desplazada se
  quedaba en un mínimo local mientras sus rivales se colocaban desde la tinta (Arimo 3348 → 27 de diferencia).
- **Líneas justificadas**: el recorte de la criba y del afinado no contaba el espacio de más entre palabras y cortaba
  el final; y al mover el cuerpo se apretaban las letras en vez de ese espacio. Ahora: Arimo 27,77 px con espacio entre
  palabras 10,30 px, frente a 27,78 y 10,28 del PDF.
- **Rayas y líneas vecinas**: en fondo limpio la criba tomaba como tinta la raya azul de la cabecera o la línea de
  debajo y descartaba todas las fuentes; con la caja leída, la cabecera pasa de Inter (diferencia 865) a Arimo 700 (13,5).
- **Espacios de más** («Sec. III.   Pág. 142582» lleva tres): medidos en la tinta, y la fuente se vuelve a elegir con
  ellos (Literata → Arimo 700, 640 → 9,4).
- **Escala horizontal** (el Tz del PDF): el nombre del ministerio va en Arimo al 62,5 % y algunas tablas al 85 %. La app
  ya la tiene, como Photoshop: la mide (Arimo ×0,630, cuerpo 54,99 frente a ×0,625 y 55,0), la dibuja y la exporta al
  SVG como transformación del texto, que sigue siendo editable.
- **Estilos dentro de una línea** (el 2,8 % de las líneas del BOE: «Primera. Objeto.», «ad personam»): la línea se
  parte en tramos, cada uno con su cara.
- **Velocidad**: el detector ya no relee lo que Tesseract cubre de punta a punta (49 → 13 s por página).

- **Armonía del documento**: la elección «con las familias del documento» dejaba entrar la familia que ya tenía la
  línea (la cara leída es siempre candidata), así que nunca cambiaba ni se probaba la escala; ya pasaba antes de la fase 2.
  En páginas degradadas el documento manda más (familias con un 25 % de las letras, hasta un 12 % peor).
- **Signos fuera de la caja de Tesseract** («1 euro» por «1 euro =» en la tabla de cambios del euro): el detector los
  trae.
- **Color en letra fina** (LICA): por mínimos cuadrados con la cobertura de la línea afinada; si cambia, otra vez la
  fuente (con la tinta más fina se leía un 400 como 300).
- **Probado y descartado**: dibujar las letras con el desenfoque que mide la página (para la pista digital): el grosor
  empeora (83,7 → 62,8 % en una página digital de entrenamiento) y el tiempo casi se dobla; queda tras un interruptor.

Dos fallos de la propia prueba, corregidos antes de medir: el «3» volado de «m³» salía como otra línea en la verdad (ya
va con la suya), y la pista digital gira la página hasta 1,2° sin girar la verdad (ahora las líneas leídas se desgiran
al marco del PDF antes de emparejarlas; sin eso, las de los bordes caían en la vecina).

## Resultados

Todo como la app (`RECREAR_COMO_APP`), «main» es la app antes de la fase 2 (`243026f`) y «nuevo», con la fase 2. Los
porcentajes de fuente son sobre las líneas encontradas sin escala horizontal; el ministerio (escalado) va aparte.
Medido con `boe_medir.py` con un solo dueño por línea leída (20-12, noche): antes, con fuentes de interlineado alto,
una línea leída contaba también en la línea de la verdad de al lado (en el BOE cambia poco; en la batería, mucho).

### BOE-ES, reserva (8 páginas de días impares, nunca miradas para afinar; 436 líneas por pista)

| Medida | Limpia: main | Limpia: nuevo | Digital: main | Digital: nuevo |
|---|---|---|---|---|
| Líneas exactas | 90,4 % | **98,4 %** | 88,3 % | 93,6 % |
| CER | 0,0041 | 0,0021 | 0,0078 | 0,0063 |
| Familia | 91,0 % | **99,3 %** | 61,1 % | 84,1 % |
| Grosor | 90,1 % | **99,1 %** | 59,9 % | 52,5 % |
| Cursiva | 98,4 % | **99,8 %** | 93,1 % | **96,7 %** |
| Cuerpo (±5 %) | 94,1 % | **99,8 %** | 70,3 % | 85,8 % |
| Error del comienzo de línea (mediana) | 0,19 px | 0,15 px | 0,27 px | 0,23 px |
| Ministerio estrechado: familia / escala bien medida | 0 % / 0 % | 90,9 % / 72,7 % | 0 % / 0 % | 63,6 % / 63,6 % |

«nuevo» es `dac0889`, el código de la fase 2 que va en la app. En la pista limpia todo pasa del 96 %. En la digital todo
mejora menos el grosor: 56 de las ~100 líneas con grosor mal son una sola página muy degradada (la tabla de cambios del
euro), donde todo el Arimo regular se lee 600 o 500; en las otras siete páginas digitales falla en pocas líneas. Probado y
descartado para eso: dibujar con el desenfoque de la página (empeora el grosor también en entrenamiento).

### BOE-ES, entrenamiento (4 de las páginas de desarrollo, pista limpia, 191 líneas)

| Medida | main | nuevo |
|---|---|---|
| Líneas exactas | 92,2 % | 99,0 % |
| CER | 0,0021 | 0,0002 |
| Familia | 87,6 % | 99,5 % |
| Grosor | 86,5 % | 99,5 % |
| Cursiva | 96,8 % | 100 % |
| Cuerpo (±5 %) | 93,5 % | 98,9 % |
| Ministerio estrechado: familia / escala | 0 % / 0 % | 100 % / 100 % |

### LICA (120 diseños: 60 + 60 plantillas; «nuevo» = el código que va en la app, dac0889)

| Medida | Entren.: main | Entren.: nuevo | Reserva: main | Reserva: nuevo |
|---|---|---|---|---|
| Textos encontrados | 94,9 % | 94,9 % | 93,7 % | 93,7 % |
| Texto exacto | 80,5 % | 80,1 % | 80,6 % | 80,8 % |
| Familia | 81,0 % | 84,0 % | 71,8 % | 72,1 % |
| Familia (las que trae el catálogo) | 85,6 % | 88,8 % | 81,8 % | 82,1 % |
| Grosor | 68,0 % | 72,1 % | 69,6 % | 68,1 % |
| Cuerpo (±5 %) | 84,0 % | 85,5 % | 78,3 % | 79,3 % |
| Interletraje | 84,6 % | 85,1 % | 76,8 % | **80,1 %** |
| Color | 68,4 % | **77,5 %** | 75,3 % | **84,3 %** |

Lo aprendido en documentos pasa poco a los diseños, salvo el color: allí faltan otras cosas (fuentes de exhibición,
familias que el catálogo no trae, texto girado 90°, grosores de fuentes variables).

### Batería sintética de documentos (28 páginas de reserva: 14 limpias y 14 digitales)

Páginas en el formato del BOE con fuentes de todo el catálogo (Roboto, Open Sans, PT Serif, Tinos…), con la verdad de
cada línea (`bateria2_generar.py`). Reserva, la app de antes frente a la de ahora (`dac0889`):

| Medida | Limpia: main | Limpia: app | Digital: main | Digital: app |
|---|---|---|---|---|
| Líneas exactas | 83,6 % | 87,1 % | 70,7 % | 70,0 % |
| CER | 0,0049 | 0,0055 | 0,0063 | 0,0059 |
| Familia | 60,3 % | **76,2 %** | 23,8 % | **42,9 %** |
| Grosor | 63,5 % | **76,2 %** | 31,8 % | 29,4 % |
| Cursiva | 96,8 % | 97,6 % | 89,7 % | 91,3 % |
| Cuerpo (±5 %) | 78,6 % | **84,9 %** | 39,7 % | **49,2 %** |
| Comienzo (px, mediana) | 0,25 | 0,19 | 1,47 | 1,40 |

Con muchas fuentes, lo aprendido en el BOE (Arimo) mejora mucho la fuente (familia +16 y +19 puntos, cuerpo +6 y +10)
y deja la lectura igual. Lo que queda lejos del 96 % es la fuente en la pista digital (escaneo o foto mediocre) y el
grosor. Cada página lleva una línea con dos estilos («Artículo 3.» en redonda y el título en cursiva, con un espacio
largo) que su verdad apunta como un solo estilo y un solo espacio: partirla en dos tramos es lo que se ve, pero la
medida no puede darlo por bueno.
