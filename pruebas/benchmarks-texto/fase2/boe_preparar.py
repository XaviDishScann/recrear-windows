"""BOE-ES (fase 2): páginas de las disposiciones bajadas con boe_bajar.py y la verdad de cada línea, sacada del PDF.
Uso: python3 -I boe_preparar.py ENTRADA SALIDA [--paginas N] [--ppp 200] [--solo-verdad]
  ENTRADA: la carpeta de boe_bajar.py (documentos.json y pdf/). De cada documento, sus N primeras páginas.
  Pistas: «limpia» (la página dibujada por poppler a PPP) y «digital» (la misma con desenfoque, ruido, compresión JPEG,
  un leve giro y luz desigual, con semilla fija por página: como un escaneo o una foto mediocre).
  La verdad de cada línea (pdfplumber): el texto exacto, su caja en píxeles, la fuente incrustada (Arimo en el BOE) con
  su grosor y cursiva, el cuerpo en píxeles y la escala horizontal (el Tz del PDF: el nombre del ministerio va en
  Arimo al 62,5 %, y eso ninguna fuente sin escalar lo dibuja). Se deja fuera el texto girado (el código de
  verificación del margen). --solo-verdad rehace la verdad sin volver a dibujar las páginas (las imágenes ya están).
  Entrenamiento o reserva por la fecha del boletín: días pares, entrenamiento; impares, reserva.
Fuente de los datos: Agencia Estatal Boletín Oficial del Estado. Nada de esto se sube al repositorio."""
import io, json, math, os, random, subprocess, sys, zlib
import numpy as np
import pdfplumber
from PIL import Image, ImageFilter

args = [a for a in sys.argv[1:] if not a.startswith("--")]
opt = lambda k, d: type(d)(sys.argv[sys.argv.index(k) + 1]) if k in sys.argv else d
N_PAG, PPP = opt("--paginas", 2), opt("--ppp", 200)
SOLO_VERDAD = "--solo-verdad" in sys.argv
for k in ("--paginas", "--ppp"):
    if k in sys.argv: args.remove(sys.argv[sys.argv.index(k) + 1])
ENT, SAL = args[:2]
os.makedirs(os.path.join(SAL, "img"), exist_ok=True)
K = PPP / 72.0

GROSOR = {"thin": 100, "extralight": 200, "light": 300, "regular": 400, "medium": 500, "semibold": 600, "bold": 700, "extrabold": 800, "black": 900}
def fuente(nombre):
    """«ULIFHJ+Arimo-BoldItalic» → (Arimo, 700, True)."""
    n = nombre.split("+", 1)[-1]
    fam, _, est = n.partition("-")
    e = est.lower().replace(" ", "")
    it = "italic" in e or "oblique" in e
    e = e.replace("italic", "").replace("oblique", "")
    return fam, GROSOR.get(e or "regular", 400), it

def lineas(pag):
    """Las líneas de la página: palabras en la misma altura (tolerancia: un tercio del cuerpo) y seguidas (un hueco de
    más de 1,5 cuerpos parte la línea, como las columnas de una tabla)."""
    pal = [w for w in pag.extract_words(extra_attrs=["fontname", "size", "upright"], use_text_flow=False) if w["upright"] and w["size"] >= 4]
    pal.sort(key=lambda w: (round(w["top"]), w["x0"]))
    out = []
    for w in pal:
        l = out[-1] if out else None
        if l and abs(w["top"] - l["top"]) <= 0.35 * w["size"] and abs(w["size"] - l["size"]) < 0.5 and 0 <= w["x0"] - l["x1"] <= 1.5 * w["size"]:
            l["pal"].append(w); l["x1"] = w["x1"]; l["bottom"] = max(l["bottom"], w["bottom"])
        else:
            out.append({"pal": [w], "x0": w["x0"], "x1": w["x1"], "top": w["top"], "bottom": w["bottom"], "size": w["size"]})
    # los volados (un «3» de «m³», una llamada): palabras sueltas de cuerpo menor dentro de una línea, que el PDF escribe
    # aparte y quedaban como otra línea; van con su línea, sin espacio si están pegadas, y en cifras voladas si suben
    for l in sorted(out, key=lambda q: q["size"]):
        if len(l["pal"]) != 1 or l not in out: continue
        w = l["pal"][0]
        hosts = [h for h in out if h is not l and h["size"] >= 1.25 * w["size"] and h["x0"] - 0.2 * h["size"] <= w["x0"] <= h["x1"] + 0.3 * h["size"]
                 and w["top"] >= h["top"] - 0.6 * h["size"] and w["bottom"] <= h["bottom"] + 0.3 * h["size"]]
        if not hosts: continue
        h = min(hosts, key=lambda q: abs((q["top"] + q["bottom"]) / 2 - (w["top"] + w["bottom"]) / 2))
        w = dict(w); w["volado"] = w["bottom"] < h["bottom"] - 0.2 * h["size"]
        h["pal"] = sorted(h["pal"] + [w], key=lambda q: q["x0"]); h["x1"] = max(h["x1"], w["x1"]); out.remove(l)
    SUP = str.maketrans("0123456789+-", "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻")
    def unir(pal, size):
        """Las palabras de la línea, con un espacio solo donde hay hueco (las partes de una palabra con otro cuerpo, como
        «m» y su «³», van juntas)."""
        t = ""
        for k, w in enumerate(pal):
            s = w["text"].translate(SUP) if w.get("volado") else w["text"]
            if k and w["x0"] - pal[k - 1]["x1"] > 0.15 * size: t += " "
            t += s
        return t
    res = []
    letras = [c for c in pag.chars if c.get("upright") and c["matrix"][3]]
    for l in out:
        texto = unir(l["pal"], l["size"])
        # la escala horizontal: el ancho de la letra sobre su alto en la matriz de texto (mediana de las letras de la línea)
        mias = [c["matrix"][0] / c["matrix"][3] for c in letras if l["x0"] - 0.5 <= c["x0"] and c["x1"] <= l["x1"] + 0.5 and abs(c["top"] - l["top"]) <= 0.35 * c["size"]]
        escala = round(float(np.median(mias)), 3) if mias else 1.0
        cuenta = {}
        for w in l["pal"]:
            if not w.get("volado"): cuenta[w["fontname"]] = cuenta.get(w["fontname"], 0) + len(w["text"])
        fam, wt, it = fuente(max(cuenta, key=cuenta.get))
        res.append({"texto": texto, "caja": [round(l["x0"] * K, 1), round(l["top"] * K, 1), round(l["x1"] * K, 1), round(l["bottom"] * K, 1)],
                    "fuente": fam, "grosor": wt, "cursiva": it, "cuerpo": round(l["size"] * K, 2), "escala_h": escala})
    return res

def parametros(semilla):
    """Los números de la degradación de una página (siempre los mismos para la misma semilla), en el orden en que se usan."""
    r = random.Random(semilla)
    return {"luz_x": r.uniform(-0.12, 0.12), "luz_y": r.uniform(-0.12, 0.12), "brillo": r.uniform(0.85, 1.0), "suma": r.uniform(0, 18),
            "escala": r.uniform(0.55, 0.8), "desenfoque": r.uniform(0.4, 1.1), "giro": r.uniform(-1.2, 1.2), "ruido": r.uniform(2, 6), "jpeg": r.randint(55, 85)}

def degradar(im, semilla):
    """Un escaneo o una foto mediocre, siempre igual para la misma página."""
    q = parametros(semilla)
    w, h = im.size
    # luz desigual: un degradado suave de brillo
    a = np.asarray(im).astype(np.float32)
    gx, gy = np.meshgrid(np.linspace(-1, 1, w), np.linspace(-1, 1, h))
    luz = 1.0 + q["luz_x"] * gx + q["luz_y"] * gy
    a = a * luz[..., None] * q["brillo"] + q["suma"]
    im = Image.fromarray(np.clip(a, 0, 255).astype(np.uint8))
    # algo de resolución perdida y desenfoque
    f = q["escala"]
    im = im.resize((int(w * f), int(h * f)), Image.BILINEAR).resize((w, h), Image.BILINEAR)
    im = im.filter(ImageFilter.GaussianBlur(q["desenfoque"]))
    # un leve giro (fondo blanco), alrededor del centro: la verdad de la pista digital lleva este giro («giro», grados)
    im = im.rotate(q["giro"], resample=Image.BICUBIC, expand=False, fillcolor=(255, 255, 255))
    # ruido del sensor
    a = np.asarray(im).astype(np.float32) + np.random.default_rng(semilla).normal(0, q["ruido"], (h, w, 1))
    im = Image.fromarray(np.clip(a, 0, 255).astype(np.uint8))
    # compresión JPEG
    b = io.BytesIO(); im.save(b, "JPEG", quality=q["jpeg"]); b.seek(0)
    return Image.open(b).convert("RGB")

docs = json.load(open(os.path.join(ENT, "documentos.json")))
muestra = []
for d in docs:
    pdf = os.path.join(ENT, "pdf", d["id"] + ".pdf")
    if not os.path.exists(pdf): continue
    with pdfplumber.open(pdf) as doc:
        for p in range(min(N_PAG, len(doc.pages))):
            ver = lineas(doc.pages[p])
            if len(ver) < 3: continue
            iid = f"{d['id']}_p{p + 1}"
            base = os.path.join(SAL, "img", iid)
            if not (SOLO_VERDAD and os.path.exists(base + ".png")):
                subprocess.run(["pdftoppm", "-r", str(PPP), "-f", str(p + 1), "-l", str(p + 1), "-png", "-singlefile", pdf, base], check=True)
            im = Image.open(base + ".png").convert("RGB")
            parte = "train" if int(d["fecha"][-2:]) % 2 == 0 else "holdout"
            comun = {"documento": d["id"], "pagina": p + 1, "fecha": d["fecha"], "seccion": d["seccion"], "ppp": PPP, "parte": parte, "lineas": ver, "w": im.size[0], "h": im.size[1]}
            muestra.append({"image_id": iid + "_limpia", "archivo": f"img/{iid}.png", "pista": "limpia", **comun})
            if not (SOLO_VERDAD and os.path.exists(base + "_digital.jpg")):
                degradar(im, zlib.crc32(iid.encode())).save(base + "_digital.jpg", quality=95)
            muestra.append({"image_id": iid + "_digital", "archivo": f"img/{iid}_digital.jpg", "pista": "digital", "giro": round(parametros(zlib.crc32(iid.encode()))["giro"], 6), **comun})
json.dump(muestra, open(os.path.join(SAL, "muestra.json"), "w"), ensure_ascii=False)
n = len(muestra) // 2
print(n, "páginas ×2 pistas;", sum(1 for m in muestra if m["parte"] == "train") // 2, "de entrenamiento,", sum(1 for m in muestra if m["parte"] == "holdout") // 2, "de reserva;",
      sum(len(m["lineas"]) for m in muestra) // 2, "líneas")
