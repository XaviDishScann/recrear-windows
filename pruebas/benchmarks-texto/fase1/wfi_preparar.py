"""WhatFontIs-Bench v2 (whatfontis/WhatFontIs-Bench, CC BY 4.0; fondos CC0; no se sube nada de él): elige las imágenes
cuya fuente está entre las que trae la app y escribe el muestra.json de prueba_fontatlas (texto, familia, grosor,
cursiva; la imagen entera, como la subiría el usuario).
Uso: python3 -I wfi_preparar.py WFI FUENTES SALIDA [--por-familia N]
  WFI: la carpeta bajada (v2/labels.jsonl y data/v2/*.parquet); FUENTES: la carpeta de fuentes de la app (cada
  familia con su metadata.json). De cada familia, las N imágenes con el CRC32 del id más bajo (siempre las mismas),
  que mezclan los tres tipos (textura, escena, objeto) y las tres dificultades.
  Entrenamiento o reserva por la familia (CRC32 del nombre, par: entrenamiento): las fuentes de reserva no se ven
  nunca al afinar. La medida oficial: acierta si es la familia (en cualquier grosor)."""
import glob, io, json, os, re, sys, zlib
import pyarrow.parquet as pq

args = [a for a in sys.argv[1:] if not a.startswith("--")]
n = int(sys.argv[sys.argv.index("--por-familia") + 1]) if "--por-familia" in sys.argv else 6
if "--por-familia" in sys.argv: args.remove(str(n))
WFI, FUENTES, SAL = args[:3]
os.makedirs(os.path.join(SAL, "img"), exist_ok=True)
cat = {}
for m in glob.glob(os.path.join(FUENTES, "*", "metadata.json")):
    d = json.load(open(m)); cat[d["family"].lower()] = d["family"]
GROSOR = {"thin": 100, "hairline": 100, "extralight": 200, "ultralight": 200, "light": 300, "regular": 400, "normal": 400, "book": 400,
          "medium": 500, "semibold": 600, "demibold": 600, "bold": 700, "extrabold": 800, "ultrabold": 800, "black": 900, "heavy": 900}
def separar(titulo):
    """«Antonio 200» → (Antonio, 200, no cursiva); «Lato Medium Italic» → (Lato, 500, cursiva). En las de Google la
    familia de WhatFontIs suele llevar el estilo pegado («Abel regular»): se quita de atrás lo que es estilo."""
    t = titulo.split(); wt, it = None, False
    while len(t) > 1:
        x = t[-1].lower().replace("-", "")
        if x in ("italic", "oblique"): it = True
        elif x.isdigit() and len(x) == 3 and wt is None: wt = int(x)
        elif x.endswith("italic") and x[:-6] in GROSOR and wt is None: wt, it = GROSOR[x[:-6]], True
        elif x in GROSOR and wt is None: wt = GROSOR[x]
        else: break
        t.pop()
    return " ".join(t), (wt or 400), it
filas = {}
for l in open(os.path.join(WFI, "v2", "labels.jsonl"), encoding="utf-8"):
    r = json.loads(l)
    fam, wt, it = separar(r["title"])
    if fam.lower() not in cat: fam = separar(r["family"])[0]
    if fam.lower() not in cat: continue
    r["family"] = fam
    filas.setdefault(fam, []).append((zlib.crc32(str(r["id"]).encode()), r, wt, it))
elegidas = {}
for fam, v in filas.items():
    for c, r, wt, it in sorted(v, key=lambda x: x[0])[:n]: elegidas[r["id"]] = (r, wt, it)
muestra = []
for f in sorted(glob.glob(os.path.join(WFI, "data", "v2", "*.parquet"))):
    ids = pq.read_table(f, columns=["id"]).column("id").to_pylist()
    k = [i for i, v in enumerate(ids) if v in elegidas]
    if not k: continue
    t = pq.read_table(f, columns=["id", "image"]).take(k).to_pylist()
    for d in t:
        r, wt, it = elegidas[d["id"]]
        iid = f"wfi_{d['id']:05d}"
        open(os.path.join(SAL, "img", f"{iid}.jpg"), "wb").write(d["image"]["bytes"])
        muestra.append({"image_id": iid, "archivo": f"img/{iid}.jpg", "text": r["text"], "font_family": cat[r["family"].lower()],
                        "font_weight": str(wt), "italic": "true" if it else "false", "condition": r["difficulty"], "tipo": r["type"],
                        "categoria": r["category"], "letras_distintas": len(set(r["text"].replace(" ", ""))),
                        "parte": "train" if zlib.crc32(r["family"].encode()) % 2 == 0 else "holdout"})
muestra.sort(key=lambda x: x["image_id"])
json.dump(muestra, open(os.path.join(SAL, "muestra.json"), "w"), ensure_ascii=False, indent=0)
print(len(muestra), "imágenes de", len({m["font_family"] for m in muestra}), "familias:",
      sum(m["parte"] == "train" for m in muestra), "entrenamiento,", sum(m["parte"] == "holdout" for m in muestra), "reserva")
