# PureDocBench (páginas en inglés): lo que la app lee de cada página frente a los bloques de texto de la verdad.
# Uso: python3 pdb_medir.py DIR_SALIDAS_SONDA [--salida X.json]
# Por pista (clean, digital_degraded, real_degraded): distancia de edición normalizada (NED, como PureDocBench: menos
# es mejor) entre el texto de la verdad (bloques de texto en su orden) y lo leído (líneas en orden de lectura), sin
# espacios (la verdad junta a veces palabras de un índice), y F1 de trigramas de letras (sin orden).
import json, sys, os, re, glob, collections, unicodedata
def norm(s): s = unicodedata.normalize("NFKC", s); return " ".join(s.split())
from rapidfuzz.distance import Levenshtein
def ned(a, b):
    # distancia de edición / longitud mayor (la NED de PureDocBench), sobre el texto entero
    if not a and not b: return 0.0
    return Levenshtein.normalized_distance(a, b)
import re
RE_L = re.compile(r"^\s*[\d.]+ \((-?[\d.]+),(-?[\d.]+),([\d.]+),([\d.]+)\) \| (.*)$")
def xycut(cajas):
    # orden de lectura por cortes XY: corta por el hueco más ancho (columnas o bloques) y lee cada trozo en orden
    if len(cajas) <= 1: return cajas
    hm = sorted(c[3] - c[1] for c in cajas)[len(cajas) // 2]
    def huecos(eje):
        iv = sorted((c[eje], c[eje + 2]) for c in cajas); res = []; fin = iv[0][1]
        for a, b in iv[1:]:
            if a > fin: res.append((a - fin, (fin + a) / 2))
            fin = max(fin, b)
        return res
    hx = [h for h in huecos(0) if h[0] >= 1.0 * hm]; hy = huecos(1)
    mejor = max([(g, 0, m) for g, m in hx] + [(g, 1, m) for g, m in hy], default=None)
    if not mejor: return sorted(cajas, key=lambda c: (c[1], c[0]))
    _, eje, m = mejor
    a = [c for c in cajas if (c[eje] + c[eje + 2]) / 2 < m]; b = [c for c in cajas if (c[eje] + c[eje + 2]) / 2 >= m]
    if not a or not b: return sorted(cajas, key=lambda c: (c[1], c[0]))
    return xycut(a) + xycut(b)
def palabras(s): s = "".join(s.lower().split()); return collections.Counter(s[i:i + 3] for i in range(len(s) - 2))
D = sys.argv[1]; sal = sys.argv[sys.argv.index("--salida") + 1] if "--salida" in sys.argv else None
G = "/tmp/work/bench/pdb/gt"; R = collections.defaultdict(list)
for f in sorted(glob.glob(os.path.join(D, "*", "*.txt"))):
    pista = os.path.basename(os.path.dirname(f)); pid = os.path.basename(f)[:-len(".png.txt")]
    g = glob.glob(os.path.join(G, "*", "*", pid.split("__real_")[0] + ".json"))
    if not g: continue
    gt = json.load(open(g[0]))
    bl = sorted([b for b in gt["layout_dets"] if b.get("text") and not b.get("ignore") and b["category_type"] not in ("table", "equation_isolated", "figure")], key=lambda b: (b.get("order") or 0))
    tg = norm(" ".join(b["text"] for b in bl))
    filas = open(f, encoding="utf-8").read().splitlines()
    lines = [l.split(" | ", 1)[1] for l in filas if " | " in l]
    tr = norm(" ".join(lines))
    cajas = []
    for l in filas:
        mm = RE_L.match(l)
        if mm: cx, cy, w, h = map(float, mm.groups()[:4]); cajas.append((cx - w / 2, cy - h / 2, cx + w / 2, cy + h / 2, mm.group(5)))
    trx = norm(" ".join(c[4] for c in xycut(cajas))) if len(cajas) == len(lines) else tr
    pg, pr = palabras(tg), palabras(tr); com = sum((pg & pr).values()); p = com / max(1, sum(pr.values())); r = com / max(1, sum(pg.values()))
    tg0, tr0, trx0 = "".join(tg.split()), "".join(tr.split()), "".join(trx.split())
    R[pista].append({"id": pid, "ned": round(ned(tg0, tr0), 4), "ned_xy": round(ned(tg0, trx0), 4), "f1": round(2 * p * r / max(1e-9, p + r), 4), "chars_gt": len(tg)})
out = {}
for pista, v in R.items():
    out[pista] = {"paginas": len(v), "ned_media": round(sum(x["ned"] for x in v) / len(v), 4), "ned_xy_media": round(sum(x["ned_xy"] for x in v) / len(v), 4), "f1_trigramas_media": round(100 * sum(x["f1"] for x in v) / len(v), 2), "casos": v}
print(json.dumps({k: {kk: vv for kk, vv in x.items() if kk != "casos"} for k, x in out.items()}, indent=1, ensure_ascii=False))
if sal: json.dump(out, open(sal, "w"), indent=1, ensure_ascii=False)
