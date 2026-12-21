"""Genera imágenes de referencia independientes para probar el dibujo del texto."""
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont
import argparse
import itertools
import json

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("fuentes", type=Path, help="Catálogo de Recrear o archivo local de una cara")
parser.add_argument("entrada", type=Path)
parser.add_argument("--reserva", action="store_true")
parser.add_argument("--cambio", nargs=2, action="append", metavar=("ORIGINAL", "NUEVO"),
                    help="Par de textos para una cara local. Admite repeticiones.")
args = parser.parse_args()
local = args.fuentes.is_file()
if args.cambio and not local:
    parser.error("--cambio requiere un archivo de fuente local")
args.entrada.mkdir()
pares = [("735,89", "735,88"), ("507.126", "902.678"), ("Línea 03", "Oferta 46")]
caras = ["Carlito", "Montserrat", "PT Sans", "Source Sans 3",
         "Raleway", "Lora", "Inter", "Noto Sans"]
tamanos = [9, 13, 17, 24]
if args.reserva:
    pares = [("123,68", "128,68"), ("490/724", "875/636"), ("Código", "Página")]
    caras = ["Oswald", "Hind", "Roboto Slab", "Playfair Display", "Work Sans",
             "Poppins", "Fira Sans", "Bitter"]
    tamanos = [10, 12, 14, 19]
pesos = [400, 700]
if local:
    # La clave de catálogo es interna. El peso y el estilo reales los aporta el archivo.
    caras, pesos = ["Cara local"], [400]
    pares = args.cambio or pares
casos = []
for i, (familia, peso, tam, (a, b)) in enumerate(itertools.product(caras, pesos, tamanos, pares)):
    slug = familia.lower().replace(" ", "-")
    ruta = args.fuentes if local else args.fuentes / slug / "files" / f"{slug}-latin-{peso}-normal.woff2"
    font = ImageFont.truetype(str(ruta), tam, layout_engine=ImageFont.Layout.RAQM)
    for version, texto in [("antes", a), ("despues", b)]:
        im = Image.new("RGB", (190, 48), "white")
        d = ImageDraw.Draw(im)
        d.text((10, 33), texto, font=font, fill="#153763", anchor="ls")
        caja = d.textbbox((10, 33), texto, font=font, anchor="ls")
        if version == "antes":
            region = caja
        assert 1 < caja[0] < caja[2] < 188 and 1 < caja[1] < caja[3] < 46
        im.save(args.entrada / f"{i}_{version}.png")
    casos.append(dict(familia=familia, peso=peso, tam=tam, a=a, b=b, caja=region))
(args.entrada / "casos.json").write_text(json.dumps(casos), encoding="utf8")
