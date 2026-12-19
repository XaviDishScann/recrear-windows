# Fase 4 · PDF de texto e informe de tipografías

Prueba: `prueba_fuentes FUENTES documento.pdf 300 SALIDA` (equivale a tests/fuentes.js de la web), con el PDF de
`tests/gen_subida.py` (Helvetica y Times sin incrustar, DejaVu Serif incrustada).

Resultado (18-12-2026): **Todo bien**, el mismo informe que la web (nativa_fuentes.json frente a web_fuentes.json).
- Los 6 tramos del PDF salen con el mismo texto, sitio y ancho que pdf.js.
- Helvetica → Arimo, Times cursiva → Tinos cursiva, DejaVu Serif → la propia fuente incrustada (con su mapa de caracteres rehecho).
- Cambio «2026 → 2027»: válido; 0 píxeles cambian fuera de la línea. Frente a un PDF hecho directamente con «2027»
  (gen_verdad_2027.py, medir_2027.py): cada letra a ≤ 0,107 px de su sitio en x e y, tinta entre 0,979 y 1,035 de la
  verdad. La diferencia que queda es el suavizado de bordes de dos dibujantes distintos (Skia y vello).
