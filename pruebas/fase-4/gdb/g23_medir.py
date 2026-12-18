# GDB typography-2 (color del texto) y typography-3 (cuerpo, grosor, alineación, espaciado, interlineado), con las
# mismas medidas que GDB (gdb/tasks/typography.py). Uso:
#   python3 g23_medir.py G1DIR RES.jsonl [...] [--salida X.json]
# G1DIR tiene muestra_t2.json y muestra_t3.json (las preguntas, con su verdad) y RES son las salidas de
# prueba_fontatlas sobre las mismas plantillas (muestra.json de typography-1: mismas imágenes e ids).
# Lo que la imagen sola no dice se aprende SOLO de la parte de entrenamiento y se mide en la de reserva:
#  - la escala entre los px de la plantilla y los de la imagen (mediana de verdad/leído del cuerpo en entrenamiento);
#  - la alineación de un texto de una sola línea (la más frecuente en entrenamiento);
#  - el interlineado de una sola línea (cuerpo × la proporción mediana de entrenamiento).
import json, sys, math, re, colorsys, statistics, unicodedata, collections

def norm(s): return " ".join(unicodedata.normalize("NFKD", s).encode("ascii", "ignore").decode().lower().split())
def lev(a, b):
    if len(a) < len(b): a, b = b, a
    prev = list(range(len(b) + 1))
    for i, ca in enumerate(a):
        cur = [i + 1]
        for j, cb in enumerate(b): cur.append(min(prev[j + 1] + 1, cur[j] + 1, prev[j] + (ca != cb)))
        prev = cur
    return prev[-1]

def parse(text):
    text = str(text).strip().lower()
    m = re.match(r"#([0-9a-f]{6})$", text)
    if m: h = m.group(1); return int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16)
    m = re.match(r"rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)", text)
    if m: return int(m.group(1)), int(m.group(2)), int(m.group(3))
    return None
def lab(r, g, b):
    def lin(c): c /= 255.0; return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4
    rl, gl, bl = lin(float(r)), lin(float(g)), lin(float(b))
    x = rl * 0.4124564 + gl * 0.3575761 + bl * 0.1804375; y = rl * 0.2126729 + gl * 0.7151522 + bl * 0.0721750; z = rl * 0.0193339 + gl * 0.1191920 + bl * 0.9503041
    f = lambda t: t ** (1.0 / 3.0) if t > 0.008856 else 7.787 * t + 16.0 / 116.0
    fx, fy, fz = f(x / 0.95047), f(y / 1.0), f(z / 1.08883)
    return 116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)
def hue(r, g, b):
    if max(r, g, b) - min(r, g, b) < 30:
        return "black" if max(r, g, b) < 40 else ("white" if min(r, g, b) > 215 else "gray")
    h, s, _ = colorsys.rgb_to_hsv(r / 255.0, g / 255.0, b / 255.0)
    if s < 0.15: return "gray"
    d = h * 360.0
    for lim, nom in ((15, "red"), (45, "orange"), (75, "yellow"), (165, "green"), (195, "cyan"), (255, "blue"), (285, "purple"), (345, "pink")):
        if d < lim: return nom
    return "red"

args = [a for a in sys.argv[1:] if not a.startswith("--")]
sal = sys.argv[sys.argv.index("--salida") + 1] if "--salida" in sys.argv else None
if sal in args: args.remove(sal)
D = args[0]; R = {}
for f in args[1:]:
    for l in open(f):
        try: v = json.loads(l)
        except Exception: continue
        R[v["id"]] = v

def filas(rows, obj):
    """Las líneas leídas del texto preguntado: las iguales a una de sus líneas o trozos suyos; si no, la más parecida."""
    on = norm(obj); out = [r for r in rows if len(norm(r["text"])) >= 2 and norm(r["text"]) in on]
    if not out and rows: out = [min(rows, key=lambda r: lev(norm(r["text"]), on))]
    # varias copias del mismo texto en la plantilla: la primera tanda (las de arriba)
    vistos, uno = set(), []
    for r in sorted(out, key=lambda r: r["y"]):
        k = norm(r["text"])
        if k in vistos: continue
        vistos.add(k); uno.append(r)
    return uno

out = {}
# ---- typography-2: color
T2 = json.load(open(f"{D}/muestra_t2.json")); o2 = {}
for var in ("base", "af"):
    o2[var] = {}
    for parte in ("train", "holdout"):
        rl, de, hb, n = [], [], 0, 0
        for t in T2:
            if t["parte"] != parte or t["image_id"] not in R: continue
            fs = filas(R[t["image_id"]].get(var) or [], t["objetivo"]); g = parse(t["verdad"])
            if g is None: continue
            n += 1
            if not fs: continue
            p = parse(fs[0]["fill"])
            rl.append(math.dist(p, g)); de.append(math.dist(lab(*p), lab(*g))); hb += hue(*p) == hue(*g)
        k = max(len(rl), 1)
        o2[var][parte] = {"preguntas": n, "respondidas": len(rl), "rgb_l2_distance": round(sum(rl) / k, 3), "delta_e_distance": round(sum(de) / k, 3),
                          "delta_e_below_5": round(100 * sum(1 for d in de if d < 5) / k, 2), "hue_bucket_accuracy": round(100 * hb / k, 2)}
out["typography-2"] = o2

# ---- typography-3: cuerpo, grosor, alineación, espaciado, interlineado
T3 = json.load(open(f"{D}/muestra_t3.json")); o3 = {}
def props(fs):
    if not fs: return None
    size = statistics.median(r["size"] for r in fs); wt = collections.Counter(r["wt"] for r in fs).most_common(1)[0][0]
    ls = statistics.median(r["sp"] / max(r["size"], 1e-9) for r in fs)
    al = lh = None
    if len(fs) >= 2:
        L = [r["x"] for r in fs]; Rr = [r["x"] + r["w"] for r in fs]; C = [r["x"] + r["w"] / 2 for r in fs]
        sp = {"left": max(L) - min(L), "right": max(Rr) - min(Rr), "center": max(C) - min(C)}
        al = min(sp, key=sp.get)
        ys = sorted(r["y"] for r in fs); lh = statistics.median(b - a for a, b in zip(ys, ys[1:]))
    return dict(size=size, wt=wt, ls=ls, al=al, lh=lh)
for var in ("base", "af"):
    P = {}
    for t in T3:
        if t["image_id"] in R: P[t["image_id"]] = props(filas(R[t["image_id"]].get(var) or [], t["objetivo"]))
    tr = [(json.loads(t["verdad"]), P.get(t["image_id"])) for t in T3 if t["parte"] == "train" and P.get(t["image_id"])]
    esc = statistics.median(g["font_size"] / p["size"] for g, p in tr if p["size"] > 0) if tr else 1.0
    al_def = collections.Counter(g["text_align"] for g, _ in tr).most_common(1)[0][0] if tr else "left"
    lh_k = statistics.median(g["line_height"] / g["font_size"] for g, _ in tr if g["font_size"]) if tr else 1.2
    o3[var] = {"escala_aprendida": round(esc, 4), "alineacion_por_defecto": al_def, "interlineado/cuerpo": round(lh_k, 3)}
    for parte in ("train", "holdout"):
        e = collections.defaultdict(list); n = 0
        for t in T3:
            if t["parte"] != parte or t["image_id"] not in R: continue
            g = json.loads(t["verdad"]); p = P.get(t["image_id"]); n += 1
            if not p: continue
            size = p["size"] * esc
            e["font_size"].append(abs(size - g["font_size"])); e["font_size_rel"].append(abs(size - g["font_size"]) / max(g["font_size"], 1))
            e["font_weight"].append(int(p["wt"]) == int(g["font_weight"]))
            e["text_align"].append((p["al"] or al_def) == g["text_align"])
            e["letter_spacing"].append(abs(p["ls"] - float(g["letter_spacing"] or 0)))
            e["line_height"].append(abs((p["lh"] * esc if p["lh"] else size * lh_k) - g["line_height"]))
        k = lambda x: max(len(x), 1)
        o3[var][parte] = {"preguntas": n, "respondidas": len(e["font_size"]),
            "font_size_mae": round(sum(e["font_size"]) / k(e["font_size"]), 3), "font_size_±5%": round(100 * sum(1 for x in e["font_size_rel"] if x <= 0.05) / k(e["font_size_rel"]), 2),
            "font_weight_accuracy": round(100 * sum(e["font_weight"]) / k(e["font_weight"]), 2), "text_align_accuracy": round(100 * sum(e["text_align"]) / k(e["text_align"]), 2),
            "letter_spacing_mae": round(sum(e["letter_spacing"]) / k(e["letter_spacing"]), 4), "line_height_mae": round(sum(e["line_height"]) / k(e["line_height"]), 3)}
out["typography-3"] = o3
print(json.dumps(out, ensure_ascii=False, indent=1))
if sal: json.dump(out, open(sal, "w"), ensure_ascii=False, indent=1)
