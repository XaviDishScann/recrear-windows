#!/usr/bin/env python3
"""Batería controlada de Xavi (fase 4): casos sintéticos con verdad exacta y reproducibles (semilla fija).

Cada caso es una imagen con 2 a 4 líneas de texto en fuentes libres (las del catálogo, OFL/Apache), dibujadas con
HarfBuzz (Pillow con raqm) para el sitio de cada letra y FreeType sin «hinting» (fontTools) para su contorno: un dibujante distinto del de la app, para no medirse consigo misma, y sin redondear nada a píxel sobre un
fondo conocido. Una de las líneas lleva «2025». Para cada caso se guarda:
  NOMBRE.png          el Original
  NOMBRE.2026.png     el mismo diseño hecho desde el origen con «2026» (la verdad del cambio)
  NOMBRE.fondo.png    el fondo limpio, sin texto
  NOMBRE.json         la verdad: por línea, familia, grosor, cuerpo, línea base, origen, espaciado, texto y el sitio de
                      cada letra (avance con su interletraje, sin ligaduras)
Fondos: liso, degradado, textura, foto (campo suave con grano); degradaciones: ninguna, ruido, jpg, giro, escaneo.
Reparto: semillas pares → entrenamiento, impares → reserva.

  python3 gen.py --fuentes /tmp/w/ttf --salida DIR --n 200 [--desde 0]
"""
import argparse, json, math, os, random
import numpy as np
from PIL import Image, ImageDraw, ImageFont, ImageFilter

FRASES = ["Informe anual {Y}", "Válido hasta el 31/12/{Y}", "Edición {Y} · Madrid", "© {Y} Estudio Norte", "Temporada {Y}",
          "Catálogo primavera {Y}", "Memoria de actividades {Y}", "Congreso Internacional {Y}", "Precios vigentes en {Y}", "Gala benéfica {Y}"]
OTRAS = ["Diseño gráfico y tipografía", "Calle Mayor 12, Valencia", "Reserva tu plaza hoy", "Equipo de comunicación", "Nueva colección",
         "Horario de 9:00 a 18:00", "Entrada libre hasta completar aforo", "Atención al cliente", "Revista mensual de arquitectura", "Precio especial: 49,90 €",
         "Taller de caligrafía", "Más información en recepción", "Concierto de jazz al aire libre", "Ofertas de fin de semana"]
FONDOS = ["liso", "degradado", "textura", "foto"]
DEGRAD = ["ninguna", "ninguna", "ruido", "jpg", "giro", "escaneo"]


def fondo(kind, w, h, rng):
    y, x = np.mgrid[0:h, 0:w].astype(np.float64)
    c0 = np.array([rng.randint(150, 255) for _ in range(3)], float)
    if kind == "liso":
        a = np.ones((h, w, 3)) * c0
    elif kind == "degradado":
        c1 = np.array([rng.randint(120, 255) for _ in range(3)], float); ang = rng.uniform(0, math.pi)
        t = ((x * math.cos(ang) + y * math.sin(ang)) - min(0, w * math.cos(ang))) / (abs(w * math.cos(ang)) + h * math.sin(ang) + 1)
        a = c0 * (1 - t[..., None]) + c1 * t[..., None]
    elif kind == "textura":
        r = np.random.default_rng(rng.randint(0, 2**31)); n = r.normal(0, 1, (h // 4 + 2, w // 4 + 2))
        n = np.asarray(Image.fromarray(((n - n.min()) / (np.ptp(n) + 1e-9) * 255).astype(np.uint8)).resize((w, h), Image.BICUBIC), float) / 255
        stripes = 0.5 + 0.5 * np.sin(x / rng.uniform(6, 14) + 3 * n)
        a = c0 * (0.82 + 0.18 * stripes[..., None])
    else:  # foto: un campo suave de colores con grano fino
        r = np.random.default_rng(rng.randint(0, 2**31)); k = []
        for _ in range(3):
            n = r.normal(0, 1, (6, 9)); n = np.asarray(Image.fromarray(((n - n.min()) / (np.ptp(n) + 1e-9) * 255).astype(np.uint8)).resize((w, h), Image.BICUBIC), float)
            k.append(n)
        a = np.stack(k, -1) * 0.55 + 110 + r.normal(0, 3, (h, w, 3))
    return np.clip(a, 0, 255)


_TT = {}
def texto_sobre(bg, lines, fuentes, w, h):
    # cada letra con su contorno exacto (FreeType sin «hinting», con suavizado) en su sitio exacto, sin redondear a píxel
    from fontTools.ttLib import TTFont
    from fontTools.pens.freetypePen import FreeTypePen
    from fontTools.pens.transformPen import TransformPen
    from fontTools.misc.transform import Transform
    a = bg.astype(np.float64).copy()
    for L in lines:
        p = fuentes[(L["fam"], L["wt"])]
        if p not in _TT: t = TTFont(p); _TT[p] = (t.getGlyphSet(), t["head"].unitsPerEm, t.getBestCmap())
        gs, up, cm = _TT[p]; k = L["size"] / up; x0 = L["gx"][0]
        pen = FreeTypePen(gs)
        for ch, gx in zip(L["chars"], L["gx"]):
            g = cm.get(ord(ch))
            if not ch.strip() or g is None: continue
            gs[g].draw(TransformPen(pen, (1, 0, 0, 1, (gx - x0) / k, 0)))
        cov = pen.array(width=w, height=h, transform=Transform(k, 0, 0, k, x0, h - L["base"]), contain=False, evenOdd=False)
        cov = cov[..., None]; col = np.array(L["color"], float)
        a = a * (1 - cov) + col * cov
    return Image.fromarray(np.clip(np.round(a), 0, 255).astype(np.uint8)).convert("RGB")


def posiciones(text, f, track):
    # el sitio de cada letra: el avance del texto anterior (con su interletraje, sin ligaduras) más el espaciado
    # con HarfBuzz el interletraje de una pareja se suma al avance de la primera letra, así que el sitio de la letra i es
    # el largo del texto hasta ella incluida menos su propio avance (el largo de lo anterior no lleva el último par)
    gx = []
    for i in range(len(text)):
        gx.append(f.getlength(text[:i + 1], features=["-liga"]) - f.getlength(text[i], features=["-liga"]) + track * i)
    return gx, f.getlength(text, features=["-liga"]) + track * (len(text) - 1 if len(text) > 1 else 0)


def degradar(im, kind, rng):
    if kind == "ruido":
        a = np.asarray(im, float) + np.random.default_rng(rng.randint(0, 2**31)).normal(0, 6, (im.height, im.width, 3)); return Image.fromarray(np.clip(a, 0, 255).astype(np.uint8)), {}
    if kind == "jpg":
        import io; b = io.BytesIO(); q = rng.choice([60, 75, 85]); im.save(b, "JPEG", quality=q); b.seek(0); return Image.open(b).convert("RGB"), {"calidad": q}
    if kind == "giro":
        g = rng.choice([-1, 1]) * rng.uniform(0.8, 3.0); return im.rotate(g, resample=Image.BICUBIC, expand=False, fillcolor=tuple(int(v) for v in np.asarray(im)[0, 0])), {"grados": g}
    if kind == "escaneo":
        a = np.asarray(im.filter(ImageFilter.GaussianBlur(0.7)), float); a = (a - 128) * 0.92 + 128 + 6 + np.random.default_rng(rng.randint(0, 2**31)).normal(0, 4, a.shape)
        return Image.fromarray(np.clip(a, 0, 255).astype(np.uint8)), {}
    return im, {}


def caso(seed, fuentes, familias, out):
    rng = random.Random(seed)
    w, h = rng.choice([(1400, 520), (1200, 600), (1600, 700)])
    kind = FONDOS[seed % 4]; deg = DEGRAD[(seed // 4) % len(DEGRAD)]
    bg = fondo(kind, w, h, rng)
    n = rng.randint(2, 4); y = rng.randint(80, 140); lines = []; con_y = rng.randrange(n)
    for i in range(n):
        fam = rng.choice(familias); wt = rng.choice(fuentes_pesos(fuentes, fam))
        size = rng.choice([28, 34, 40, 48, 56, 64, 72]) if i == 0 else rng.choice([24, 28, 32, 36, 40, 48])
        f = ImageFont.truetype(fuentes[(fam, wt)], size=size, layout_engine=ImageFont.Layout.RAQM)
        txt = (rng.choice(FRASES) if i == con_y else rng.choice(OTRAS)).replace("{Y}", "2025")
        track = rng.choice([0, 0, 0, 0.5, 1, 2, -0.5]) * size / 40
        gx, ancho = posiciones(txt, f, track)
        x0 = rng.randint(40, 90)
        if x0 + ancho > w - 30:
            continue
        # un color que se lea sobre ese fondo
        bm = bg[max(0, y - size):y + 10, x0:int(x0 + ancho)].reshape(-1, 3).mean(0)
        col = [rng.randint(0, 70) for _ in range(3)] if bm.mean() > 120 else [rng.randint(200, 255) for _ in range(3)]
        L = {"text": txt, "fam": fam, "wt": wt, "size": size, "track": track, "x": x0, "base": y, "color": col, "chars": list(txt), "gx": [x0 + g for g in gx], "ancho": ancho}
        lines.append(L); y += int(size * rng.uniform(1.5, 2.2))
        if y > h - 40: break
    if not any("2025" in L["text"] for L in lines) or y > h:
        return None
    im = texto_sobre(bg, lines, fuentes, w, h)
    # la misma línea hecha con 2026 desde el origen (mismo sitio de inicio, sus propios avances)
    lines26 = []
    for L in lines:
        L2 = dict(L)
        if "2025" in L["text"]:
            f = ImageFont.truetype(fuentes[(L["fam"], L["wt"])], size=L["size"], layout_engine=ImageFont.Layout.RAQM)
            L2["text"] = L["text"].replace("2025", "2026"); L2["chars"] = list(L2["text"]); gx, an = posiciones(L2["text"], f, L["track"]); L2["gx"] = [L["x"] + g for g in gx]; L2["ancho"] = an
        lines26.append(L2)
    im26 = texto_sobre(bg, lines26, fuentes, w, h)
    imd, dinfo = degradar(im, deg, random.Random(seed * 7 + 1))
    im26d, _ = degradar(im26, deg, random.Random(seed * 7 + 1))
    fd, _ = degradar(Image.fromarray(bg.astype(np.uint8)), deg, random.Random(seed * 7 + 1))
    name = f"c{seed:05d}"
    ext = ".jpg" if deg == "jpg" else ".png"
    if deg == "jpg":
        imd.save(os.path.join(out, name + ext), quality=95)  # ya degradada en memoria; se guarda casi sin pérdida
    else:
        imd.save(os.path.join(out, name + ext))
    im26d.save(os.path.join(out, name + ".2026.png")); fd.save(os.path.join(out, name + ".fondo.png"))
    v = {"archivo": name + ext, "semilla": seed, "parte": "train" if seed % 2 == 0 else "holdout", "w": w, "h": h, "fondo": kind, "degradacion": deg, **dinfo,
         "lineas": [{k: L[k] for k in ("text", "fam", "wt", "size", "track", "x", "base", "color", "gx", "ancho")} for L in lines]}
    json.dump(v, open(os.path.join(out, name + ".json"), "w"), ensure_ascii=False)
    return name


def fuentes_pesos(fuentes, fam):
    return sorted({w for (f, w) in fuentes if f == fam})


if __name__ == "__main__":
    ap = argparse.ArgumentParser(); ap.add_argument("--fuentes", required=True); ap.add_argument("--salida", required=True)
    ap.add_argument("--n", type=int, default=200); ap.add_argument("--desde", type=int, default=0)
    a = ap.parse_args(); os.makedirs(a.salida, exist_ok=True)
    idx = json.load(open(os.path.join(a.fuentes, "indice.json")))
    fuentes = {}
    for fam, ws in idx.items():
        for w in ws:
            p = os.path.join(a.fuentes, f"{fam.replace(' ', '')}-{w}.ttf")
            if os.path.exists(p): fuentes[(fam, w)] = p
    # solo las de texto: fuera las decorativas de una sola cara y las de letras de adorno, que no son lo que se mide
    familias = sorted({f for (f, _) in fuentes})
    hechos, s = 0, a.desde
    while hechos < a.n:
        if caso(s, fuentes, familias, a.salida): hechos += 1
        s += 1
    print(hechos, "casos en", a.salida)
