"""Rótulos subpíxel de referencia reproducibles con Pillow, RAQM y FreeType."""
import argparse
import json
import math
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont, ImageOps
from fontTools.ttLib import TTFont

ESCALA = 16
SERIES = {
    "ajuste": (
        ["DejaVuSans.ttf", "DejaVuSans-Bold.ttf", "DejaVuSerif-Italic.ttf",
         "NimbusRoman-Bold.otf", "NimbusSans-Regular.otf", "C059-BdIta.otf"],
        ["Vector Águila", "AVATAR 827492", "Taller de edición", "VIAJES"],
        ["ספרים חדשים", "الكتاب الجديد"],
        [(24.375, 0.375, 2.125), (33.5, -0.5, -1.25),
         (17.25, 0.75, 1.75), (40.25, -0.625, 0.0)],
    ),
    "reserva": (
        ["DejaVuSansMono.ttf", "DejaVuSerif-Bold.ttf", "DejaVuSans-Oblique.ttf",
         "NimbusMonoPS-BoldItalic.otf", "NimbusRoman-Italic.otf", "C059-Roman.otf",
         "URWBookman-Light.otf", "P052-Bold.otf"],
        ["Gestión Pública", "MÉTODO 153.921", "Volar a Málaga", "AVENTURA",
         "Edición técnica", "Trabajo Global"],
        ["מערכת עריכה", "دراسة الكتاب"],
        [(21.75, 0.5625, -1.0625), (31.375, -0.375, 2.625),
         (14.5, -0.1875, 1.125), (44.125, 1.0625, 0.0),
         (27.875, -0.6875, 0.0), (36.625, 0.0, 1.875)],
    ),
}


def dibujar(path, texto, escritura, cuerpo, sp, ws, indice):
    font = ImageFont.truetype(str(path), round(ESCALA * cuerpo), index=indice, layout_engine=ImageFont.Layout.RAQM)
    alto = round(ESCALA * cuerpo * 2)
    ancho = round(font.getlength(texto) + ESCALA * (2 * cuerpo + len(texto) * abs(sp) + texto.count(" ") * abs(ws)))
    if ancho * alto > 100_000_000:
        raise ValueError("Rótulo demasiado grande para la referencia 16×")
    im = Image.new("L", (ancho, alto))
    lapiz = ImageDraw.Draw(im)
    x0, y = round(ESCALA * cuerpo * 0.8125), round(ESCALA * cuerpo * 1.25)
    if escritura == "arabe":
        # Conservar las formas contextuales y las ligaduras de las palabras.
        x = x0
        for palabra in reversed(texto.split(" ")):
            lapiz.text((round(x), y), palabra, font=font, fill=255, anchor="ls", direction="rtl")
            x += font.getlength(palabra) + font.getlength(" ") + ws * ESCALA
    elif not sp and not ws:
        lapiz.text((x0, y), texto, font=font, fill=255, anchor="ls")
    else:
        # Kerning del par anterior incluido en la longitud del prefijo.
        opciones = {"features": ["-liga", "-clig"]}
        visual = texto[::-1] if escritura == "hebreo" else texto
        for i, letra in enumerate(visual):
            x = font.getlength(visual[:i + 1], **opciones) - font.getlength(letra, **opciones)
            x += x0 + ESCALA * (i * sp + visual[:i].count(" ") * ws)
            lapiz.text((round(x), y), letra, font=font, fill=255, anchor="ls", **opciones)
    limites = im.getbbox()
    if not limites:
        raise ValueError("Rótulo sin tinta")
    l, t, r, b = limites
    if l == 0 or t == 0 or r == ancho or b == alto:
        raise ValueError("La tinta toca el borde del lienzo de referencia")
    margen = 5 * ESCALA
    w = (r - l + 2 * margen + ESCALA - 1) // ESCALA
    h = (b - t + 2 * margen + ESCALA - 1) // ESCALA
    recorte = im.crop((l - margen, t - margen, l - margen + w * ESCALA, t - margen + h * ESCALA))
    return ImageOps.invert(recorte.resize((w, h), Image.Resampling.BOX))


def muestras(a):
    if a.serie == "local":
        if not a.archivo or not a.texto:
            raise ValueError("Para la serie local hacen falta --archivo y --texto")
        if a.escritura == "natural" and (a.espaciado or a.espacios):
            raise ValueError("Para espaciado personalizado elige una escritura compatible")
        if a.escritura == "arabe" and a.espaciado:
            raise ValueError("La referencia árabe conserva las uniones y admite solo separación de palabras")
        yield a.archivo, a.indice, [(a.escritura, a.texto, a.cuerpo, a.espaciado, a.espacios)]
        return
    archivos, latinos, rtl, valores = SERIES[a.serie]
    for archivo in archivos:
        yield archivo, 0, [("latino", t, *vals) for t, vals in zip(latinos, valores, strict=True)]
    for archivo in ["DejaVuSans.ttf", "DejaVuSans-Bold.ttf"]:
        yield archivo, 0, [(s, t, tam, sp if s == "hebreo" else 0.0, ws)
                           for s, t in zip(("hebreo", "arabe"), rtl, strict=True)
                           for tam, sp, ws in valores[:2]]


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("serie", choices=[*SERIES, "local"])
    p.add_argument("destino", type=Path)
    p.add_argument("directorios", type=Path, nargs="+")
    p.add_argument("--archivo")
    p.add_argument("--indice", type=int, default=0)
    p.add_argument("--texto")
    p.add_argument("--escritura", choices=["natural", "latino", "hebreo", "arabe"], default="natural")
    p.add_argument("--cuerpo", type=float, default=32.0)
    p.add_argument("--espaciado", type=float, default=0.0)
    p.add_argument("--espacios", type=float, default=0.0)
    a = p.parse_args()
    a.destino.mkdir(parents=True, exist_ok=False)
    casos = []
    for archivo, indice, lineas in muestras(a):
        if Path(archivo).name != archivo or indice < 0:
            raise ValueError("Identificador de cara inválido")
        path = next((d / archivo for d in a.directorios if (d / archivo).is_file()), None)
        if not path:
            raise FileNotFoundError(archivo)
        with TTFont(path, fontNumber=indice) as font:
            familia = font["name"].getBestFamilyName()
            peso = font["OS/2"].usWeightClass
            cursiva = bool(font["head"].macStyle & 2)
            mapa = font.getBestCmap()
        for escritura, texto, cuerpo, espaciado, espacios in lineas:
            if not all(ord(c) in mapa for c in texto):
                raise ValueError((archivo, texto))
            if not 3 <= len(texto) <= 160 or not 6 <= cuerpo <= 256 or texto != texto.strip():
                raise ValueError("La muestra requiere 3–160 caracteres y un cuerpo de 6–256 px")
            if any(not math.isfinite(x) or not (x * ESCALA).is_integer() for x in (cuerpo, espaciado, espacios)):
                raise ValueError("Usa múltiplos de 1/16 px")
            if abs(espaciado) > 0.35 * cuerpo or abs(espacios) > cuerpo or (espacios and " " not in texto):
                raise ValueError("Espaciado fuera del rango medible")
            img = dibujar(path, texto, escritura, cuerpo, espaciado, espacios, indice)
            nombre = f"{len(casos):03}.png"
            img.save(a.destino / nombre)
            casos.append(dict(archivo=nombre, fuente=archivo, familia=familia, peso=peso, cursiva=cursiva,
                              escritura=escritura, texto=texto, cuerpo=cuerpo, espaciado=espaciado, espacios=espacios))
            if a.serie == "local":
                casos[-1]["indice"] = indice
    (a.destino / "muestra.json").write_text(json.dumps(casos, indent=2, ensure_ascii=False), encoding="utf8")


if __name__ == "__main__":
    main()
