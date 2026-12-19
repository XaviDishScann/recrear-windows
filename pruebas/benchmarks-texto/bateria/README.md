# Batería de 10 propiedades (r200c, 200 casos generados)

200 casos con texto de fuentes conocidas sobre fondos lisos, degradados, foto y ruido (b200: 101 entrenamiento, 99 reserva).
En cada caso se cambia «2025» por «2026» y se mide la recreación nativa:

- base: el método de la web (medida sin afinar).
- af: la app nativa (criba de todas las fuentes, afinado al subpíxel, color del texto).
- afx: af con Precisión máxima.

Binario pb12 (2026-12-18 22:28). Tabla: r200c_tabla.txt (porcentaje de casos o líneas que cumplen cada umbral).

| propiedad | base tr/ho | nativa tr/ho | nativa + Precisión máxima tr/ho |
|---|---|---|---|
| 1 fuente exacta (familia+grosor) | 56,3 / 59,0 | 82,8 / 82,0 | 82,8 / 82,0 |
| 2 Hausdorff ≤ 0,5 px | 27,3 / 25,9 | 75,1 / 76,2 | 75,1 / 76,2 |
| 3 interletraje | 49,8 / 51,1 | 81,7 / 81,2 | 81,7 / 81,2 |
| 4 línea base ≤ 0,25 px | 50,6 / 35,2 | 82,4 / 81,2 | 82,4 / 81,2 |
| 5 grosor ±2 % | 41,2 / 46,4 | 65,9 / 69,9 | 65,9 / 69,9 |
| 6 espaciado ≤ 0,1 px | 34,9 / 33,5 | 71,0 / 73,7 | 71,0 / 73,7 |
| 7 sustitución 0 px fuera | 80,0 / 83,3 | 84,2 / 84,4 | 84,2 / 88,9 |
| 8 PSNR ≥ 40 dB | 23,8 / 22,2 | 23,8 / 22,2 | 25,7 / 26,3 |
| 8 sin restos de la letra vieja | 90,1 / 66,7 | 88,1 / 69,7 | 88,1 / 60,6 |


Medido con medir.py (fuentes TTF del generador en /tmp/w/ttf).

## r200e (binario pb21, 2026-12-19): los mismos 200 casos con lo nativo de hoy

Fondo por píxel, clave de color, caja de la lectura, banda de la línea, texto justificado y confusiones con sentido.
Tabla: r200e_tabla.txt (tabla.py la saca de los tres .json).

| propiedad | base tr/ho | nativa tr/ho (r200c → r200e) | + Precisión máxima tr/ho |
|---|---|---|---|
| 1 fuente exacta (familia+grosor) | 56,1 / 58,0 | 82,8 / 82,0 → **91,2 / 84,4** | 91,2 / 84,4 |
| 2 Hausdorff ≤ 0,5 px | 27,9 / 26,5 | 75,1 / 76,2 → **79,7 / 77,3** | 79,7 / 77,3 |
| 3 interletraje | 49,2 / 51,5 | 81,7 / 81,2 → **91,2 / 86,6** | 91,2 / 86,6 |
| 4 línea base ≤ 0,25 px | 50,8 / 36,2 | 82,4 / 81,2 → **88,9 / 86,6** | 88,9 / 86,6 |
| 5 grosor ±2 % | 40,5 / 45,5 | 65,9 / 69,9 → **69,6 / 70,2** | 69,6 / 70,2 |
| 6 espaciado ≤ 0,1 px | 34,6 / 33,0 | 71,0 / 73,7 → **78,2 / 75,0** | 78,2 / 75,0 |
| 7 sustitución 0 px fuera | 82,1 / 82,2 | 84,2 / 84,4 → 84,2 / 80,0 | 83,2 / 85,6 |
| 8 PSNR ≥ 40 dB | 25,7 / 23,2 | 25,7 / 23,2 | 27,7 / 27,3 |
| 8 sin restos de la letra vieja | 90,1 / 68,7 | 88,1 / 69,7 → 86,1 / 66,7 | 87,1 / 62,6 |

Lo tipográfico (1 a 6) sube en entrenamiento y en reserva. Lo del fondo (7 y 8) queda igual o un poco peor en reserva:
es lo siguiente que mirar.

## r200g (19-12-2026): 200 casos nuevos, catálogo de 215 familias y segundo lector

Generados de nuevo con `fase-4/bateria/gen.py` y las 215 familias de la app pasadas a TTF (más candidatas que antes:
no se compara cifra a cifra con r200c/r200e, que usaban 114). Binario con el segundo lector (PP-OCRv5) y la lectura de
«línea sola». Tabla completa: r200g_tabla.txt.

| propiedad | método de la web tr/ho | nativa tr/ho | + Precisión máxima tr/ho |
|---|---|---|---|
| 1 fuente exacta (familia+grosor) | 63,4 / 58,4 | **87,9 / 87,7** | 87,9 / 87,7 |
| 2 Hausdorff ≤ 0,5 px | 25,2 / 28,8 | 80,0 / 76,4 | 80,0 / 76,4 |
| 3 interletraje | 56,3 / 56,5 | 88,7 / 88,1 | 88,7 / 88,1 |
| 4 línea base ≤ 0,25 px | 50,0 / 39,0 | 87,9 / 87,3 | 87,9 / 87,3 |
| 5 grosor ±2 % | 47,4 / 43,6 | 69,4 / 73,0 | 69,4 / 73,0 |
| 6 espaciado ≤ 0,1 px | 34,2 / 35,7 | 75,8 / 77,2 | 75,8 / 77,2 |
| 7 sustitución 0 px fuera | 82,5 / 76,0 | 81,4 / 76,0 | 78,3 / 76,0 |
| 7 cambio válido | 94,0 / 90,0 | 94,0 / 91,0 | 94,0 / 91,0 |
| 8 PSNR ≥ 40 dB | 28,0 / 19,0 | 28,0 / 19,0 | 30,0 / 27,0 |
| 8 sin restos de la letra vieja | 84,0 / 62,0 | 87,0 / 66,0 | 88,0 / 67,0 |
| texto exacto | 85,8 / 79,5 | 85,2 / 79,8 | 85,2 / 79,8 |

Lejos del 96 % en esta batería (fondos de foto y textura con ruido, JPEG, giro y escaneo): lo que más falta es el grosor
del trazo, la reconstrucción del fondo (PSNR) y leer el texto en los fondos difíciles. El segundo lector apenas cambia
el texto exacto aquí: los fallos son sobre todo de localización de líneas, no de lectura.
