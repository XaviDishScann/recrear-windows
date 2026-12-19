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
