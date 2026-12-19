# GDB (Graphic Design Benchmark), tareas de tipografía, 852 preguntas

Plantillas reales de diseño con su verdad (familia, color, cuerpo, grosor, alineación). Train y holdout separados
(lo aprendido, como la escala o la alineación por defecto, sale solo de train). base = método de la web; af = app nativa.

Última pasada: binario pfa17 (2026-12-18 23:43, catálogo libre de 212 familias OFL/Apache).

| tarea | métrica | base train / holdout | nativa train / holdout |
|---|---|---|---|
| typography-1 | familia top-1 | 48,8 / 51,1 | 59,1 / 61,2 |
| typography-1 | F1 macro | — | 39,9 / 36,6 |
| typography-2 | color, distancia RGB (menos es mejor) | 45,6 / 33,5 | 42,4 / 30,2 |
| typography-2 | color ΔE < 5 | 66,1 / 74,3 | 69,3 / 77,8 |
| typography-3 | cuerpo ±5 % | 52,0 / 53,9 | 55,8 / 58,7 |
| typography-3 | grosor | 64,7 / 66,4 | 71,3 / 72,8 |
| typography-3 | alineación | 64,7 / 62,6 | 64,7 / 62,6 |

Notas: cuando el texto preguntado se lee exacto, la familia acierta ~75 %; la lectura de plantillas (45–55 %) es lo que
más limita typography-1. El error medio del cuerpo empeora por unos pocos casos muy lejos (la mediana mejora).
Archivos: typography1_pfa17.json, typography23_pfa17.json (pfa6 = pasada anterior).
