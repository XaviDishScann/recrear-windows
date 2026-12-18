# GDB typography-1 (Font Family Classification): la familia que la app nativa decide para el texto preguntado,
# frente a la verdad. Uso: python3 g1_medir.py MUESTRA.json RES.jsonl [...] [--salida X.json]
# La familia de la respuesta: las líneas leídas que son el texto preguntado (si hay varias iguales, la familia que más
# se repite); si ninguna es igual, las que son trozos suyos, por su largo. Exactitud top-1 y F1 macro (como GDB), con
# entrenamiento y reserva por separado.
import json, sys, re, unicodedata, collections

def norm(s): return " ".join(unicodedata.normalize("NFKD", s).encode("ascii", "ignore").decode().lower().split())
def fam(s): return re.sub(r"\s+", " ", s.strip().lower())

args = [a for a in sys.argv[1:] if not a.startswith("--")]
sal = sys.argv[sys.argv.index("--salida") + 1] if "--salida" in sys.argv else None
if sal in args: args.remove(sal)
M = {x["image_id"]: x for x in json.load(open(args[0]))}
R = {}
for f in args[1:]:
    for l in open(f):
        try: v = json.loads(l)
        except Exception: continue
        R[v["id"]] = v

def decide(rows, obj):
    if not rows: return None
    on = norm(obj)
    igual = [r for r in rows if norm(r["text"]) == on]
    if igual: return collections.Counter(r["fam"] for r in igual).most_common(1)[0][0]
    peso = collections.Counter()
    for r in rows: peso[r["fam"]] += len(r["text"])
    return peso.most_common(1)[0][0]

def f1_macro(pares):
    clases = set(g for g, _ in pares) | set(p for _, p in pares if p)
    f1s = []
    for c in clases:
        tp = sum(1 for g, p in pares if g == c and p == c); fp = sum(1 for g, p in pares if g != c and p == c); fn = sum(1 for g, p in pares if g == c and p != c)
        if tp + fp + fn == 0: continue
        pr = tp / (tp + fp) if tp + fp else 0; rc = tp / (tp + fn) if tp + fn else 0
        f1s.append(2 * pr * rc / (pr + rc) if pr + rc else 0)
    return round(100 * sum(f1s) / len(f1s), 2) if f1s else None

out = {}
for var in ("base", "af"):
    o = {}
    for parte in ("train", "holdout"):
        pares = []
        for i, v in R.items():
            t = M[i]
            if t["parte"] != parte: continue
            pares.append((fam(t["font_family"]), fam(decide(v.get(var) or [], t["objetivo"]) or "")))
        n = len(pares)
        o[parte] = {"preguntas": n, "acierto_top1": round(100 * sum(1 for g, p in pares if g == p) / n, 2) if n else None, "f1_macro": f1_macro(pares)}
    out[var] = o
print(json.dumps(out, ensure_ascii=False, indent=1))
if sal: json.dump(out, open(sal, "w"), ensure_ascii=False, indent=1)
