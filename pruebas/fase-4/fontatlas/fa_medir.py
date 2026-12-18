# FontAtlas-100K: lo que leyó la app nativa (prueba_fontatlas) frente a la verdad de metadata.csv.
# Uso: python3 fa_medir.py MUESTRA.json RES1.jsonl [RES2.jsonl ...] [--salida X.json]
# Por imagen: texto exacto y CER, familia, grosor, cursiva, identidad (las tres a la vez) y cuerpo (±2 % y ±5 %).
# Se informa aparte entrenamiento y reserva, cada condición (limpia, desenfoque, contraste, giro) y las familias que
# la web también tiene frente a las 35 añadidas al catálogo de prueba.
import json, sys, collections

def lev(a, b):
    if len(a) < len(b): a, b = b, a
    prev = list(range(len(b) + 1))
    for i, ca in enumerate(a):
        cur = [i + 1]
        for j, cb in enumerate(b): cur.append(min(prev[j + 1] + 1, cur[j] + 1, prev[j] + (ca != cb)))
        prev = cur
    return prev[-1]

args = [a for a in sys.argv[1:] if not a.startswith("--")]
sal = sys.argv[sys.argv.index("--salida") + 1] if "--salida" in sys.argv else None
if sal in args: args.remove(sal)
M = {x["image_id"]: x for x in json.load(open(args[0]))}
WEB = set(json.load(open("/tmp/w/ttf/indice.json")))
R = {}
for f in args[1:]:
    for l in open(f):
        try: v = json.loads(l)
        except Exception: continue
        R[v["id"]] = v

def medir(var):
    filas = []
    for i, v in R.items():
        t = M[i]; rows = v.get(var) or []
        verdad = t["text"]; fam = t["font_family"]; wt = int(t["font_weight"]); it = t["italic"] == "true"; size = float(t["font_size_px"])
        if rows:
            r = min(rows, key=lambda r: lev(r["text"], verdad))
            txt = " ".join(x["text"] for x in rows) if len(rows) > 1 else r["text"]
        else:
            r = None; txt = ""
        cer = lev(txt, verdad) / max(1, len(verdad))
        d = dict(parte=t["parte"], cond=t["condition"], web=fam in WEB, texto=txt == verdad, cer=min(1.0, cer), leida=r is not None)
        if r:
            d.update(familia=r["fam"] == fam, grosor=r["wt"] == wt, cursiva=bool(r["it"]) == it, ident=r["fam"] == fam and r["wt"] == wt and bool(r["it"]) == it,
                     cuerpo2=abs(r["size"] - size) / size <= 0.02, cuerpo5=abs(r["size"] - size) / size <= 0.05)
        else:
            d.update(familia=False, grosor=False, cursiva=False, ident=False, cuerpo2=False, cuerpo5=False)
        filas.append(d)
    return filas

def resumen(F):
    n = len(F)
    if not n: return {}
    p = lambda k: round(100 * sum(1 for f in F if f[k]) / n, 2)
    return {"imagenes": n, "texto_exacto": p("texto"), "CER_medio": round(sum(f["cer"] for f in F) / n, 4), "familia": p("familia"), "grosor": p("grosor"),
            "cursiva": p("cursiva"), "identidad(fam+grosor+cursiva)": p("ident"), "cuerpo±2%": p("cuerpo2"), "cuerpo±5%": p("cuerpo5")}

out = {}
for var in ("base", "af"):
    F = medir(var); o = {}
    for parte in ("train", "holdout"):
        G = [f for f in F if f["parte"] == parte]
        o[parte] = {"todo": resumen(G), "familias_de_la_web": resumen([f for f in G if f["web"]]), "familias_añadidas": resumen([f for f in G if not f["web"]]),
                    "por_condicion": {c: resumen([f for f in G if f["cond"] == c]) for c in ("clean", "blur", "contrast", "rotation")}}
    out[var] = o
print(json.dumps(out, ensure_ascii=False, indent=1))
if sal: json.dump(out, open(sal, "w"), ensure_ascii=False, indent=1)
