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
- 19-dic 15:25: `svg.rs` hecho (piezas movidas como elSVG; prueba `tests/svg.rs`). Interfaz en la app: `codigo/app/src/estudio.rs`
  (Vista: barra Cancelar · Elegir · Texto · Deshacer · Rehacer · − % + · coincide · Listo; lienzo con rueda, botón central o espacio,
  teclas 0/1/+/−, clic/doble clic en el %; inspector x, y, color, Borrar) y en `app.rs` el botón «Estudio» (abrir_estudio), el
  modo Estudio en `ui()` y la exportación con los cambios (`con_estudio`). Compila; falta su prueba (tests/estudio.rs con egui_kittest).

- 20-dic: edición tipo Photoshop, por orden de valor (pedido de Xavi: «editar cualquier documento como si estuviera en
  Photoshop, con la mayor fluidez posible; más opciones por ROI, no agregar cosas por agregar»):
  - Al abrir el Estudio sin «Editar texto», el texto se lee solo en segundo plano (la ventana sigue libre; rueda y «Leyendo
    el texto…» en la barra). Al acabar, si no hay cambios, se pasa a la escena con el texto: un clic en una letra elige el
    texto entero (palabra, número, nombre, la línea), no la letra suelta; un doble clic escribe en él con el cursor donde se
    pinchó (`Estudio::letra_en`). Con cambios ya hechos, «Usar el texto leído» pasa a él (avisa de que se pierden).
  - Inspector de texto: el texto entero editable en un campo, fuente con buscador (las 215 familias y las instaladas),
    grosor (con su nombre), cursiva, tamaño, ancho (escala horizontal) e interletraje, al momento y para varios textos a la
    vez. Una línea del documento pasa a ser texto al primer cambio (`tocar_doc`: sus letras se esconden y lo de detrás se
    reconstruye). Arrastrar un número se deshace de una vez (`guardar_gesto`, 1,5 s).
  - Arreglo: cambiar el color de una línea del documento no se veía (cambiaba en su caja, que no se pinta).
  - Ctrl+C / Ctrl+X / Ctrl+V (copiar, cortar, pegar; un texto de otro programa se pega como texto nuevo con el estilo del
    elegido), Ctrl+D (duplicar), cuentagotas (I: el color exacto del Original) y «Borrar zona» (E: relleno según el
    contenido; armónico en lo liso, MI-GAN en lo que tiene dibujo; el relleno se elige entero con un clic).
  - Pruebas: `codigo/estudio/tests/coherencia.rs` (documento: color, estilo, duplicar, pegar, borrar zona; repintado por
    zonas = todo y deshacer devuelve las letras) y `codigo/app/tests/texto.rs` (ventana real con egui_kittest: el cartel
    `prueba/fase4/estudio_texto.png`, clic en la «M» = el texto entero, doble clic y escribir; «Detener» del afinado).

## Qué falta

- Hecho el 22-dic: la prueba de interfaz como interfaz.js, `codigo/app/tests/estudio.rs` (24 de 24, ver
  `pruebas/fase-7/interfaz/README.md`). Con egui_kittest hay que usar `with_step_dt(1.0 / 60.0)`: con 0,25 s por paso el doble clic no existe.
- Hecho después: buscar y reemplazar (Ctrl+F), elegir con recuadro, alinear y repartir. Siguiente por valor: panel de capas.
- Medida de rendimiento nativa (tiempos de cada tecla, arrastre y zoom; `Vista::tiempos` los guarda) y las cifras de la web
  (pedirlas a la tarea principal, que tiene Chrome 153).
- Comprobar con Chrome que el SVG con piezas movidas es el de la web (pedirlo a la tarea principal).
- CI de Windows para el crate estudio y la app (GitHub Actions estaba bloqueado por pagos el 19-dic).
- Unir a main con todo pasando.
