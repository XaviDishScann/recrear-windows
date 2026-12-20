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

## Resultados

(se completan con la medida final)
