# Fase 4: la edición de texto en la app de escritorio (prueba real)

Prueba: codigo/app/tests/texto.rs, en la ventana de verdad (egui_kittest), con la factura del corpus de la web
(prueba/fase4/factura_0_003.png, 1240 × 1754 px). Lo mismo que haría Xavi:

1. Suelta la factura y pulsa «Recrear»: idéntica al Original (0 píxeles distintos).
2. Pulsa «Editar texto»: la app lee 38 cajas de texto (unos 2 minutos en el Linux de pruebas, con otras cuatro pruebas
   a la vez) y las enseña en un panel a la derecha, con la fuente de cada una (captura t1-texto.png). Sin cambios, la
   capa de texto se ve idéntica al Original: 0 píxeles distintos.
3. Cambia «15/07/2025» por «15/07/2026» (Intro): solo cambian 1.001 píxeles, todos dentro de la caja de esa fecha
   (0 fuera); la fecha nueva sale en su fuente (Libre Baskerville), alineada a la derecha como la original
   (fecha_antes_despues.png, capturas t2 y t3).
4. «Exportar → SVG con texto editable»: las 38 cajas van como <text> con su fuente (39 líneas: una caja tiene dos), y
   el SVG dibujado por otro programa (resvg) coincide con lo que enseña la app en el 99,64 % de los píxeles (±16
   niveles). El PNG exportado es exactamente lo que enseña la app.

Con todo el texto vivo (no solo lo cambiado), la página difiere del Original en un 2,1 % de los píxeles: donde la
lectura falla, el texto vivo enseña lo leído. En esta factura: «FACTURAR A» leído junto («FACTURARA»), «Nº» como «N°»
y «E14369887» como «El4369887». Lo cambiado y todo lo demás, sin pasar a texto vivo, se ve idéntico al Original.

Archivos: registro.txt (lo que imprime la prueba), las capturas, el SVG y el PNG exportados, y
factura_titulo_todo_editable.png (el título FACTURA con todo el texto vivo, tras arreglar una mancha en la C).
