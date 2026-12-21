"""Patrón técnico de microcontornos para el benchmark de Afinar contornos.

Usa las fuentes de prueba/preparar_texto.py y Pillow con FreeType. La opción --factor
multiplica las celdas por eje sin agrandar los trazos ni reducir el detalle.
"""
import argparse
import hashlib
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ESCALA = 4


def generar(fuentes, factor):
    w, h = 288 * factor, 144 * factor
    s = ESCALA
    imagen = Image.new("RGB", (w * s, h * s), "#f9fbfd")
    dibujo = ImageDraw.Draw(imagen)

    def fuente(nombre, px):
        fichero = fuentes / nombre / "files" / f"{nombre}-latin-400-normal.woff2"
        return ImageFont.truetype(str(fichero), px * s, layout_engine=ImageFont.Layout.BASIC)

    titulo = fuente("tinos", 14)
    cifra = fuente("arimo", 9)
    tinta, azul, rojo = "#15223d", "#146b89", "#b33c26"
    for fila in range(factor):
        for col in range(factor):
            x, y = 288 * col, 144 * fila

            def punto(u, v):
                return round((x + u) * s), round((y + v) * s)

            dibujo.text(punto(8, 4), f"Sección Ñ-{fila+1}  ·  Ø 8,25 ± 0,03 mm", font=titulo, fill=tinta)
            dibujo.text(punto(276, 8), f"{col+1:02d}/26", font=cifra, fill=azul, anchor="rt")
            # Tres curvas cúbicas de distinto grosor con cruces y cambios de curvatura.
            for j, color in enumerate([azul, rojo, tinta]):
                curva = []
                for i in range(545):
                    t = i / 544
                    u = 1 - t
                    a, b, c, d = [(30, 76, -10, 44), (44, 0, 90, 28), (38, 60, 12, 39)][j]
                    v = a*u**3 + 3*b*t*u*u + 3*c*t*t*u + d*t**3
                    curva.append(punto(8 + 272*t, v))
                dibujo.line(curva, fill=color, width=2+j)
            # Anillos, huecos y cifras centrados en una retícula de fase subpíxel variable.
            for i in range(18):
                r, k = divmod(i, 6)
                u, v = 9 + k*45, 58 + r*26
                color = [tinta, rojo, azul][(i+r) % 3]
                dibujo.rectangle([punto(u, v), punto(u+44, v+24)], outline=azul, width=2)
                centro = u + 10 + (i % 4) / s
                for radio in [2.25, 4.5, 7]:
                    caja = [punto(centro-radio, v+12-radio), punto(centro+radio, v+12+radio)]
                    dibujo.ellipse(caja, outline=color, width=(i % 3)+2)
                dibujo.line([punto(centro-8, v+12), punto(centro+8, v+12)], fill=tinta, width=1)
                dibujo.text(punto(u+42.5, v+13), f"{i:02d}-{(i+9)%10}", font=cifra, fill=tinta, anchor="rm")
    return imagen.resize((w,h), Image.Resampling.BOX)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("fuentes", type=Path)
    p.add_argument("salida", type=Path)
    p.add_argument("--factor", type=int, choices=range(1,9), default=1)
    args = p.parse_args()
    im = generar(args.fuentes, args.factor)
    im.save(args.salida, format="PNG")
    print(im.width, im.height, hashlib.sha256(args.salida.read_bytes()).hexdigest())


if __name__ == "__main__":
    main()
