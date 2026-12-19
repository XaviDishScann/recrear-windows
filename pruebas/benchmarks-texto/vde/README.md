# VDE (edición de texto en imágenes reales): 380 casos

380 casos de VDE (237 de cambiar un texto por otro, 143 de borrar un texto), mitad entrenamiento y mitad reserva.
Cada caso es una imagen real (diapositivas, carteles, fotos con texto) con la orden de la verdad: qué texto cambiar
y por cuál, o qué texto borrar, y la imagen esperada.

Qué hace la app en cada caso: lee la imagen (nativa, sin navegador), busca la línea que lleva el texto pedido,
la cambia o la borra en la capa de texto editable y repinta el fondo debajo. Se guarda el resultado (archivo por caso
y PNG) y se mide con vde_medir.py:

- caja_hallada: la app encuentra la línea que hay que tocar.
- fuera_0px: fuera de la caja de la verdad no cambia ni un píxel.
- texto_ok: en el resultado se lee el texto pedido (o, al borrar, ya no se lee el texto borrado).
- psnr/ssim de la región y de la página frente a la imagen esperada (la esperada es de otro editor, así que solo
  orienta: la letra que elige la app puede ser otra parecida).

## Resultado (binarios del 2026-12-19; tres trozos en paralelo)

| medida | entrenamiento (189) | reserva (191) |
|---|---|---|
| caja hallada | 96,3 % | 90,6 % |
| 0 píxeles cambiados fuera | 68,8 % | 73,3 % |
| texto correcto | 75,1 % | 74,4 % |
| PSNR de la página (mediana) | 31,6 dB | 31,4 dB |

Cambiar: 119 / 118 casos, caja hallada 95,8 / 90,7 %, texto correcto 61,3 / 59,3 %, lectura del resultado
(mediana) 1,00 / 0,98.
Borrar: 70 / 73 casos, caja hallada 97,1 / 90,4 %, texto correcto 98,6 / 98,6 %.

Detalle completo en resultado.json.

## Dónde falla (lo comprobado a mano)

- Cambiar con el texto correcto (60 %) es lo más difícil. En el caso 48241 (título sobre una hoja y nubes) la app
  encuentra y cambia la línea, pero elige Josefin Sans en vez de Carlito: la hoja ensucia la tinta medida.
- El resto de fallos está sin repasar caso a caso; queda para la lista de limitaciones (fase 10).
