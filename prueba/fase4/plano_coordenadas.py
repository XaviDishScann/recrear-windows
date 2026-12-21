# Genera plano_borde.jpg: un plano con 42 celdas y su coordenada («00-9», 18 px, Arimo) abajo a la derecha, casi
# pegada al borde de la celda, en papel lavanda con grano y JPEG. Así llegó el informe de Xavi: al editar «00-9» quedaba
# una mancha negra (la raya del borde leída como «|», y la red de relleno devolviendo ceros).
#   python plano_coordenadas.py CARPETA_FUENTES [SALIDA.jpg]
# CARPETA_FUENTES: la de prueba/preparar_texto.py (Arimo, de @fontsource, Apache 2.0).
import random, sys
from PIL import Image, ImageDraw, ImageFont

fuentes = sys.argv[1]
salida = sys.argv[2] if len(sys.argv) > 2 else "plano_borde.jpg"
f = ImageFont.truetype(f"{fuentes}/arimo/files/arimo-latin-400-normal.woff2", 18)
random.seed(11)
W, H = 700, 420
im = Image.new("RGB", (W, H), (221, 223, 235)); px = im.load()
for y in range(H):
    for x in range(W):
        v = random.randint(-5, 5); r, g, b = px[x, y]; px[x, y] = (r + v, g + v + 1, b + v + 2)
d = ImageDraw.Draw(im)
for fila in range(7):
    for col in range(6):
        x0, y0 = 10 + col * 112, 10 + fila * 58
        d.rectangle([x0, y0, x0 + 108, y0 + 54], outline=(77, 77, 77), width=3)
        t = f"{fila:02d}-{col + 4}"
        d.text((x0 + 108 - 3 - d.textlength(t, font=f) - 2, y0 + 54 - 3 - 17), t, font=f, fill=(4, 5, 10))
im.save(salida, quality=72)
print(salida)
