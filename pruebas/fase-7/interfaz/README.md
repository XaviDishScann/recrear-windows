# Fase 7: interfaz del Estudio (como tests/interfaz.js)

Prueba: `codigo/app/tests/estudio.rs` (ventana real con egui_kittest, eventos de ratón y teclado, pasos de 1/60 s).
Imagen: `prueba/imagenes/openmoji_castillo.png` (o RECREAR_PRUEBA_IMG). Resultado del 22-dic sobre main c75a9cf: 24 de 24 bien
(`estudio_interfaz.txt`):
- rueda acerca (117,6 % → 1115,8 %) y el punto bajo el ratón no se mueve; botón central y espacio + arrastrar mueven la vista;
- teclas 1 (100 %), 0 (ajustar), + y −; clic en el % = ajustar; doble clic = escribir 250 %; botones + y −;
- nombres de «Elegir» y «Texto» al pasar el ratón;
- elegir una pieza y arrastrarla (16 movimientos, 20 ms), zonas = todo tras arrastrar, Ctrl+Z, Ctrl+Mayús+Z, flechas,
  texto nuevo «Hola», Listo, y el SVG exportado lleva la pieza movida.

Ojo: egui_kittest avanza 0,25 s por paso por defecto; con eso un doble clic nunca llega a serlo (el límite de egui es 0,3 s).
La prueba usa `with_step_dt(1.0 / 60.0)`.

Cómo correrla: `cd codigo/app && RECREAR_FUENTES=~/rec_texto/fuentes RECREAR_PRUEBA_SALIDA=/tmp/int cargo test --release --test estudio -- --nocapture`
