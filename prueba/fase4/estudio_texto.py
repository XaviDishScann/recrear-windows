# Genera estudio_texto.png: la prueba del Estudio con texto grande (como un cartel «DOOMSDAY») y una línea con nombre y
# número. Al pinchar una letra, el Estudio tiene que elegir el texto entero, no la letra.
#   python estudio_texto.py CARPETA_FUENTES [SALIDA.png]
# CARPETA_FUENTES: la de prueba/preparar_texto.py (fuentes libres de @fontsource: Anton y Arimo, OFL y Apache).
import sys
from PIL import Image, ImageDraw, ImageFont

fuentes = sys.argv[1]
salida = sys.argv[2] if len(sys.argv) > 2 else "estudio_texto.png"
im = Image.new("RGB", (1100, 420), (250, 247, 240))
d = ImageDraw.Draw(im)
grande = ImageFont.truetype(f"{fuentes}/anton/files/anton-latin-400-normal.woff2", 170)
normal = ImageFont.truetype(f"{fuentes}/arimo/files/arimo-latin-700-normal.woff2", 44)
d.text((90, 40), "DOOMSDAY", font=grande, fill=(122, 18, 24))
d.text((96, 300), "Nº 123.456 · María López", font=normal, fill=(30, 30, 36))
im.save(salida, optimize=True)
print(salida, im.size, "DOOMSDAY", d.textbbox((90, 40), "DOOMSDAY", font=grande), "línea 2", d.textbbox((96, 300), "Nº 123.456 · María López", font=normal))
