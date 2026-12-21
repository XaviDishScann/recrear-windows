"""Panel fijo de edición. Las referencias se guardan fuera del manifiesto del lector."""
import argparse
import hashlib
import io
import json
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

# Caso, familia, cuerpo en píxeles, calidad JPEG, ruido, texto buscado y reemplazo.
CASOS = [
    ("tabla", "Arimo", 14, None, 0, "31.08", "64.57"),
    ("rejilla", "Tinos", 11, 70, 3, "180,25", "307,61"),
    ("sombra", "Lato", 13, 54, 7, "417.09", "692.58"),
    ("mixta", "Cousine", 12, 46, 9, "2.184,06", "5.731,49"),
]


def generar(fuentes, destino):
    destino.mkdir(parents=True, exist_ok=True)
    muestras, verdad = [], {}
    for k, (caso, familia, tam, calidad, ruido, viejo, nuevo) in enumerate(CASOS):
        rng = np.random.default_rng(921024 + k)
        w, h = 432, 186
        y, x = np.mgrid[:h, :w]
        luz = np.zeros_like(x, dtype=float) if k < 2 else (35 * x / w + 13 * np.sin(y / 14))
        papel = np.array([246, 248, 250]) - luz[..., None] + rng.normal(0, ruido, (h, w, 1))
        if k == 3:
            papel[(y // 25) % 2 == 1] -= np.array([22, 12, 0])
        fondo = Image.fromarray(np.clip(papel, 0, 255).astype(np.uint8))
        dibujo = ImageDraw.Draw(fondo)

        def fuente(nombre, px, peso=400):
            slug = nombre.lower().replace(" ", "-")
            ruta = fuentes / slug / "files" / f"{slug}-latin-{peso}-normal.woff2"
            return ImageFont.truetype(str(ruta), px, layout_engine=ImageFont.Layout.RAQM)

        dibujo.text((10, 7), f"CONTROL  ·  LOTE 0{k + 1}       Lecturas sin validar",
                    font=fuente("Arimo", 14, 700), fill=(44, 55, 72))
        columnas = [10, 112, 212, 314, 421]
        for xx in columnas:
            dibujo.line((xx, 32, xx, 157), fill=(103, 113, 128), width=1 + k % 2)
        for j in range(6):
            dibujo.line((10, 32 + 25 * j, 421, 32 + 25 * j), fill=(103, 113, 128))
        dibujo.text((12, 162), "NO EDITAR   |   Ref. 031-08   |   20/12/2026",
                    font=fuente("Arimo", 11), fill=(31, 37, 47))
        filas = [
            ["A-001", "718.03", "20,08", "22.13 %"],
            ["B-101", "071.81", "117,13", "11.07 %"],
            ["C-010", "1.080,12", viejo, "09.10 %"],
            ["D-111", "300.12", viejo[:-1] + str((int(viejo[-1]) + 1) % 10), "07.40 %"],
            ["E-100", "08.10", "30,81", "03.18 %"],
        ]
        celdas = []
        for j, fila in enumerate(filas):
            for i, texto in enumerate(fila):
                nom = "Arimo" if i == 0 else ("Tinos" if k == 3 and i == 1 else familia)
                f = fuente(nom, tam, 700 if i == 0 else 400)
                caja = [columnas[i] + 2, 34 + j * 25, columnas[i + 1], 57 + j * 25]
                xy = (caja[2] - 3, caja[1] + 16)
                celdas.append(dict(texto=texto, familia=nom, caja=caja, objetivo=(i, j) == (2, 2)))
                if (i, j) == (2, 2):
                    objetivo = (xy, f)
                else:
                    dibujo.text(xy, texto, font=f, anchor="rs", fill=(19, 30, 46))

        def pintar(texto):
            im = fondo.copy()
            xy, f = objetivo
            ImageDraw.Draw(im).text(xy, texto, font=f, anchor="rs", fill=(19, 30, 46))
            b = io.BytesIO()
            if calidad:
                im.save(b, "JPEG", quality=calidad)
            else:
                im.save(b, "PNG")
            return b.getvalue()

        ruta = caso + (".jpg" if calidad else ".png")
        antes = pintar(viejo)
        despues = pintar(nuevo)
        (destino / ruta).write_bytes(antes)
        (destino / (caso + "_ideal" + Path(ruta).suffix)).write_bytes(despues)
        muestras.append(dict(image_id=caso, archivo=ruta, parte="holdout", a=viejo, b=nuevo))
        verdad[caso] = dict(cuerpo=tam, jpeg=calidad, ruido=ruido, celdas=celdas,
                            original=hashlib.sha256(antes).hexdigest(), ideal=hashlib.sha256(despues).hexdigest())
    for archivo, datos in [("muestra.json", muestras), ("verdad.json", verdad)]:
        (destino / archivo).write_text(json.dumps(datos, ensure_ascii=False, indent=2), encoding="utf-8")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("fuentes", type=Path)
    cli.add_argument("salida", type=Path)
    args = cli.parse_args()
    generar(args.fuentes, args.salida)
