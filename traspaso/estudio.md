# Traspaso: fase 7, el Estudio (rama `estudio-fase7`)

Lo lleva la tarea «Estudio de Recrear nativo (fase 7)». Este archivo se actualiza y se sube cada vez que se termina algo,
para que otro agente pueda seguir desde aquí. El índice general (`traspaso/README.md`) lo lleva la tarea principal en `main`.

## Qué es la fase 7 (del plan, Claude Doc «Recrear nativo para Windows: plan completo», rev 17)

«El Estudio. Inspector, lienzo por zonas y deshacer. Terminada cuando: coherencia.js e interfaz.js pasan y rendimiento.js
mejora o iguala.» En la web son `herramientas/integracion/p20_lienzo.js` (lienzo por zonas), `base/codigo/p2_inspector.js`
(inspector) y el editor de `index.html` (líneas ~6385-6800: ED, edSnap/edRestore, punteros y teclas).

Reglas que lo condicionan (decididas por Xavi):
- 18-dic: la interfaz nativa es nueva y minimalista, no una copia de la web. Lo idéntico es el resultado.
- Sin cambios en el Estudio, lo que se exporta debe ser byte a byte lo de la versión validada; con cambios, lo que haría la web
  con los mismos gestos.
- No tocar `codigo/texto` (tarea principal) ni `codigo/nucleo` (1:1 con la web). Cambios ahí se piden por el coordinador.
- No hacer push a `main`. La unión a `main` va con todas las pruebas pasando, también en Windows real (GitHub Actions).

## Fuentes de la web

El código de la app web está en la subida `/mnt/project-files/uploads/hearth/249d7769-6c69-400c-80a7-0ec96e2ef99d`
(zip, carpeta `Recrear/`). Descomprimir con `unzip -q ARCHIVO -d ~/web`. Pruebas de la fase: `tests/coherencia.js`,
`tests/interfaz.js`, `tests/rendimiento.js` (+ `compara_rendimiento.py`, `coherencia.py`).

## Diseño (decidido en esta tarea)

- Crate nuevo `codigo/estudio` (sin interfaz): la escena editable es la `EscenaDoc` de `recrear-texto` (piezas + cajas de texto),
  más las transformaciones de cada pieza (dx, dy, sx, sy, giro, como `e.t` de la web) guardadas aparte por id de pieza, porque
  `Pieza` no tiene campo `t` y `codigo/texto` no se toca.
- Lienzo por zonas: una superficie Skia del tamaño de la imagen; al cambiar algo se repinta solo su zona (recorte en píxeles
  enteros) con las piezas que la tocan (rejilla de búsqueda como `lzRejilla`). La medida es la de la app nativa: píxeles distintos
  del Original a tamaño real (tolerancia 0), también por zonas.
- Deshacer: copia de cada pieza en `Arc`, reutilizada mientras no cambie (como LZ_COPIA); tras las operaciones del texto
  (`set_text`, `al_dia`) se compara cada pieza con su copia para saber qué cambió (y qué zona repintar).
- Elegir: por geometría, de arriba abajo, sin capa oculta ni «Corrección exacta» (bloqueada), como `lzPick`.
- Vista: la imagen de la escena en una textura de la GPU; al acercar se ven sus píxeles tal cual (vecino más cercano).
- SVG con cambios: como `elSVG` de la web (`<g id transform="translate rotate scale translate">`). Sin cambios, igual que
  `svg_editable::svg` (prueba que lo vigila).
- Interfaz (`codigo/app/src/estudio.rs`): herramientas Elegir (V) y Texto (T), deshacer/rehacer, zoom (rueda, arrastre con
  espacio o botón central, teclas 0/1/+/−, clic en el % = ajustar, doble clic = escribir el %), Listo y Cancelar, inspector mínimo.

## Pruebas

- `codigo/estudio/tests/coherencia.rs`: los gestos de coherencia.js (elegir, arrastrar, soltar, deshacer, rehacer, flechas,
  borrar, deshacer el borrado, texto nuevo, texto vacío descartado, texto del documento y deshacerlo). Tras cada uno: lo
  pintado por zonas = pintarlo todo, el % por zonas = medirlo todo, y deshacer deja la escena igual que la copia.
- Interfaz: prueba con egui_kittest en `codigo/app/tests/`.
- Rendimiento: tiempos nativos de los mismos gestos; las cifras de la web hay que pedirlas a la tarea principal (tiene Chrome 153).

## Datos que hacen falta (se pierden con el contenedor)

- Tesseract del sistema para compilar `recrear-texto` en Linux: `apt-get install -y libtesseract-dev libleptonica-dev tesseract-ocr clang`.
- Fuentes y tessdata: `python3 -I prueba/preparar_texto.py ~/rec_texto` (baja de npm y de GitHub). Luego
  `RECREAR_FUENTES=~/rec_texto/fuentes RECREAR_TESSDATA=~/rec_texto/tessdata`.

## Estado

- 19-dic 15:00: plan y diseño hechos.
- 19-dic 15:45: crate `codigo/estudio` hecho (escena.rs: escena, orden, rejilla, elegir, mover, flechas, borrar, texto nuevo,
  escribir en una línea del documento, deshacer/rehacer con copias reutilizadas; lienzo.rs: pintado y medida por zonas).
  Prueba de coherencia pasando en las 14 imágenes y en un documento: ver `pruebas/fase-7/coherencia/README.md`.
- Hallazgo importante: las zonas se pintan SIN recorte (con recorte Skia cambia un nivel el borde suavizado de las piezas
  cortadas). No volver a poner `clip_rect` en `Lienzo::pintar`.

## Qué falta

- SVG con cambios (svg.rs), interfaz en la app (estudio.rs), prueba de interfaz, medida de rendimiento.
- Pedir a la tarea principal: cifras de rendimiento.js de la web, y comprobar con Chrome que el SVG con cambios es el de la web.
