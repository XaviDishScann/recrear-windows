# Fase 7: coherencia del Estudio (como tests/coherencia.js)

Prueba: `codigo/estudio/tests/coherencia.rs`. Tras cada gesto, lo pintado por zonas se compara con pintarlo todo de nuevo
(píxel a píxel) y los píxeles distintos del Original medidos por zonas con medirlo todo de nuevo. Deshacer y rehacer se
comparan pieza a pieza con la copia guardada.

Resultado (19-dic, rama estudio-fase7):
- 14 imágenes de `prueba/imagenes` (de 24 a 65.909 piezas), 12 pasos cada una (en openmoji_cerebro no hay pieza de tamaño
  medio cerca del centro: solo inicio y texto): 0 píxeles distintos entre zonas y todo en todos los pasos, el mismo número de
  píxeles distintos del Original, deshacer/rehacer/deshacer el borrado con 0 piezas distintas de la copia, la caja vacía se
  descarta. Al abrir, 0 píxeles distintos del Original en las 14. Detalle: `coherencia_14.json`, `coh14.log`.
- Documento (carta_0_001.png del corpus de la web, 17 cajas): doble clic elige la línea, « xyz» al final, fondo
  reconstruido, coherente; deshacer devuelve sus letras y 0 píxeles distintos del Original.

Hallazgo: con un recorte (clip) Skia pinta el borde suavizado de una pieza que el recorte corta con un nivel de diferencia
(medido: 2 a 7 px por gesto en openmoji_castillo). Por eso las zonas se pintan sin recorte: las piezas que tocan la zona se
pintan enteras y solo se lee la zona.

Cómo correrla:
```
cd codigo/estudio
RECREAR_FUENTES=~/rec_texto/fuentes RECREAR_COH_SALIDA=/tmp/coh.json cargo test --release --test coherencia coherencia -- --exact --nocapture
RECREAR_WEB=~/web/Recrear RECREAR_FUENTES=~/rec_texto/fuentes RECREAR_TESSDATA=~/rec_texto/tessdata cargo test --release --test coherencia coherencia_documento -- --nocapture
```
