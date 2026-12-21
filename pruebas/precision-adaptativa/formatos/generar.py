"""Láminas deterministas de 1050 × 150 y 2100 × 300. PDF y SVG contienen primitivas."""
import argparse
import random
from pathlib import Path

import numpy as np
from PIL import Image
from reportlab.pdfgen.canvas import Canvas

ANCHO, ALTO = 1050, 150
CALIDADES = (27, 67, 96)
SERIES = (9317, 40823)
TINTA = (23, 43, 61)
ROJO = (216, 18, 75)
PAPEL = (251, 252, 253)
# Dígitos de prueba, una columna por bit.
DIGITOS = ("75557", "26227", "71747", "71717", "55711", "74717", "74757", "71111", "75757", "75717")


def hex_rgb(rgb):
    return "#%02x%02x%02x" % rgb


def generar(destino, serie, escala):
    w, h = ANCHO * escala, ALTO * escala
    destino.mkdir(parents=True)
    datos = np.full((h, w, 3), PAPEL, np.uint8)
    azar = random.Random(serie)
    svg = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {ANCHO} {ALTO}">']
    pdf = Canvas(str(destino / "carta.pdf"), pagesize=(w * .36, h * .36), invariant=1)
    pdf.transform(.36 * escala, 0, 0, -.36 * escala, 0, h * .36)

    def color(rgb):
        pdf.setFillColorRGB(*(c / 255 for c in rgb))

    def rect(x, y, a, b, rgb):
        datos[y*escala:(y+b)*escala, x*escala:(x+a)*escala] = rgb
        color(rgb)
        pdf.rect(x, y, a, b, stroke=0, fill=1)
        svg.append(f'<rect x="{x}" y="{y}" width="{a}" height="{b}" fill="{hex_rgb(rgb)}"/>')

    def disco(x, y, r, rgb):
        color(rgb)
        pdf.circle(x, y, r, stroke=0, fill=1)
        svg.append(f'<circle cx="{x}" cy="{y}" r="{r}" fill="{hex_rgb(rgb)}"/>')
        # Referencia independiente de cobertura de los bordes con 16 × 16 submuestras.
        n = 16
        a = int(np.ceil(r * escala))
        xp, yp = x * escala, y * escala
        yy, xx = np.ogrid[-a:a, -a:a]
        cobertura = np.zeros((2*a, 2*a), np.float64)
        for d in (np.arange(n) + .5) / n:
            for e in (np.arange(n) + .5) / n:
                cobertura += (yy + d)**2 + (xx + e)**2 <= (r * escala)**2
        alfa = cobertura[:, :, None] / (n*n)
        region = datos[yp-a:yp+a, xp-a:xp+a]
        region[:] = np.rint(rgb * alfa + region * (1-alfa))

    rect(0, 0, ANCHO, ALTO, PAPEL)
    # Perfil de luminancia, rampa cromática y campos de color.
    offset = azar.randrange(64)
    for i in range(256):
        rect(12+i, 10, 1, 21, (i, i, i))
        rect(12+i, 33, 1, 21, (i, 255-i, (i//3+offset) % 256))
    for i in range(28):
        for j in range(9):
            rgb = tuple(azar.randrange(256) for _ in range(3))
            rect(12+i*9, 60+j*9, 8, 8, rgb)
    for i in range(30):
        rect(274+i*2, 10, 1, 128, TINTA if i % 2 else ROJO)

    # 22 × 11 dígitos de 3 × 5 px y 13 × 8 de 6 × 10, con bajo y alto contraste.
    for x0, n, filas, paso, tam in [(350, 22, 11, 9, 1), (510, 13, 8, 14, 2)]:
        for j in range(filas):
            for i in range(n):
                cifra = azar.choice(DIGITOS)
                rgb = [TINTA, (193, 192, 189), ROJO, (19, 131, 113)][j % 4]
                for y, bits in enumerate(cifra):
                    for x in range(3):
                        if int(bits) & (4 >> x):
                            rect(x0+i*(tam*5+2)+x*tam, 10+j*paso+y*tam, tam, tam, rgb)
    for i in range(6):
        rect(350, 125+i*3, 325, 1, [TINTA, ROJO][i % 2])

    # Curvas de radio fraccional e intersticios de 0,5 px a 2 px.
    for j in range(3):
        for i in range(8):
            x, y = 712+i*44, 29+j*46
            for k in range(8):
                r = 20 - (k//2)*4 - (k % 2)*[.5, 1., 2.][j]
                rgb = PAPEL if k % 2 else [TINTA, ROJO][(i+j) % 2]
                disco(x, y, r, rgb)
    # Franjas de control en los cuatro extremos.
    for x, y, a, b, rgb in [(0, 0, ANCHO, 1, TINTA), (0, ALTO-1, ANCHO, 1, ROJO),
                             (0, 1, 1, ALTO-2, TINTA), (ANCHO-1, 1, 1, ALTO-2, ROJO)]:
        rect(x, y, a, b, rgb)
    pdf.showPage()
    pdf.save()
    (destino / "carta.svg").write_text("\n".join(svg + ["</svg>"]), encoding="utf-8")
    np.save(destino / "referencia.npy", datos, allow_pickle=False)
    imagen = Image.fromarray(datos)
    imagen.save(destino / "carta.png")
    for q in CALIDADES:
        jpg = destino / f"q{q}.jpg"
        imagen.save(jpg, quality=q, subsampling=0 if q == 96 else 2)
        (destino / f"q{q}.jpeg").write_bytes(jpg.read_bytes())


def lotes():
    for serie in SERIES:
        for escala in (1, 2):
            yield f"s{serie}-x{escala}", serie, escala


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("destino", type=Path)
    args = parser.parse_args()
    for nombre, serie, escala in lotes():
        generar(args.destino / nombre, serie, escala)
