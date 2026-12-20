"""LICA (fase 2): lo que lee «Editar texto» en cada diseño (prueba_fontatlas como la app: texto, fuente, grosor, cursiva,
cuerpo, interletraje y color de cada línea) frente a la verdad del diseño (lica_preparar.py).
Uso: python3 -I lica_medir.py MUESTRA.json RES.jsonl [--salida X.json] [--catalogo DIR_FUENTES]
Cada línea leída va al texto del diseño cuya caja (con un margen del 15 %) la cubre más (al menos la mitad de la línea;
si empatan, la caja más pequeña: un texto dentro de otro); un texto de varias líneas junta las suyas de arriba abajo.
Medidas, por parte (entrenamiento, reserva):
  - encontrados: textos con alguna línea leída encima;
  - exactos (espacios aparte) y CER del texto; también sin distinguir mayúsculas;
  - de la línea más larga del texto: familia exacta, grosor exacto, cursiva, cuerpo con menos del 5 % de error,
    interletraje con menos de 0,5 px (o del 2 % del cuerpo) de error, y color a menos de 24 en RGB;
  - con --catalogo, lo mismo solo en los textos cuya familia trae la app (las demás no las puede acertar).
Los textos girados se cuentan aparte («girados»)."""
import json, math, os, sys, unicodedata

args = [a for a in sys.argv[1:] if not a.startswith("--")]
opt = lambda k: sys.argv[sys.argv.index(k) + 1] if k in sys.argv else None
sal, catd = opt("--salida"), opt("--catalogo")
for v in (sal, catd):
    if v in args: args.remove(v)
M = {x["image_id"]: x for x in json.load(open(args[0]))}
R = {}
for l in open(args[1]):
    try: v = json.loads(l); R[v["id"]] = v
    except Exception: pass
CAT = {d.replace("-", " ").lower() for d in os.listdir(catd)} if catd else None

def norm(s): return " ".join(unicodedata.normalize("NFC", s).split())
def lev(a, b):
    if len(a) < len(b): a, b = b, a
    prev = list(range(len(b) + 1))
    for i, ca in enumerate(a):
        cur = [i + 1]
        for j, cb in enumerate(b): cur.append(min(prev[j + 1] + 1, cur[j] + 1, prev[j] + (ca != cb)))
        prev = cur
    return prev[-1]
def rgb(h): return [int(h[i:i + 2], 16) for i in (1, 3, 5)] if h and len(h) == 7 else None

def centro(r):
    x, y, w, s, a = r["x"], r["y"], max(r.get("w", 0.0), 1.0), r["size"], r.get("ang", 0.0)
    u, v = w / 2, -0.3 * s
    return x + math.cos(a) * u - math.sin(a) * v, y + math.sin(a) * u + math.cos(a) * v

def caja_leida(r):
    x, y, w, s, a = r["x"], r["y"], max(r.get("w", 0.0), 1.0), r["size"], r.get("ang", 0.0)
    c, sn = math.cos(a), math.sin(a)
    pts = [(x + c * u - sn * v, y + sn * u + c * v) for u in (0, w) for v in (-0.75 * s, 0.15 * s)]
    return [min(p[0] for p in pts), min(p[1] for p in pts), max(p[0] for p in pts), max(p[1] for p in pts)]

def cubre(caja, b):
    """La parte de la línea (caja) que cae dentro de b."""
    iw = max(0.0, min(caja[2], b[2]) - max(caja[0], b[0])); ih = max(0.0, min(caja[3], b[3]) - max(caja[1], b[1]))
    return iw * ih / max(1e-6, (caja[2] - caja[0]) * (caja[3] - caja[1]))

casos = []
for i, t in M.items():
    v = R.get(i)
    if v is None: continue
    leidas = [(centro(r), r) for r in (v.get("af") or [])]
    # cada línea leída, a un solo texto: el que más la cubre (con su margen), y entre iguales el de caja más pequeña
    ancha = lambda b: [b[0] - max(4.0, 0.15 * (b[2] - b[0])), b[1] - max(4.0, 0.15 * (b[3] - b[1])), b[2] + max(4.0, 0.15 * (b[2] - b[0])), b[3] + max(4.0, 0.15 * (b[3] - b[1]))]
    dueno = {}
    for k, (c, r) in enumerate(leidas):
        cl = caja_leida(r); mejor = None
        for ti, tx in enumerate(t["textos"]):
            b = tx["caja"]; f = cubre(cl, ancha(b)); area = (b[2] - b[0]) * (b[3] - b[1])
            if f >= 0.5 and (mejor is None or f > mejor[0] + 1e-6 or (abs(f - mejor[0]) <= 1e-6 and area < mejor[1])): mejor = (f, area, ti)
        if mejor: dueno[k] = mejor[2]
    for ti, tx in enumerate(t["textos"]):
        mias = [(c, r) for k, (c, r) in enumerate(leidas) if dueno.get(k) == ti]
        mias.sort(key=lambda m: (round(m[0][1] / max(4.0, 0.5 * (tx["cuerpo"] or 8))), m[0][0]))
        texto = norm(" ".join(r["text"] for _, r in mias)); ver = norm(tx["texto"])
        d = {"id": i, "parte": t["parte"], "categoria": t["categoria"], "girado": bool(tx["giro"]) if tx["giro"] is not None else True,
             "en_catalogo": (tx["fuente"].lower() in CAT) if CAT is not None else True, "encontrado": bool(mias),
             "exacto": texto.replace(" ", "") == ver.replace(" ", ""), "exacto_may": texto.replace(" ", "").lower() == ver.replace(" ", "").lower(),
             "errores": lev(texto.replace(" ", ""), ver.replace(" ", "")), "letras": len(ver.replace(" ", "")), "verdad": ver, "leido": texto, "fuente_v": tx["fuente"]}
        if mias:
            _, r = max(mias, key=lambda m: len(m[1]["text"]))
            cv, cl = rgb(tx["color"]), rgb(r.get("fill"))
            sz = tx["cuerpo"] or 0.0
            d.update(fam=r["fam"], fam_ok=r["fam"].lower() == tx["fuente"].lower(), wt_ok=r["wt"] == tx["grosor"], it_ok=bool(r["it"]) == tx["cursiva"],
                     cuerpo_ok=sz > 0 and abs(r["size"] - sz) / sz < 0.05, tracking_ok=abs(r.get("sp", 0.0) - tx["interletraje"]) <= max(0.5, 0.02 * sz),
                     color_ok=bool(cv and cl) and math.dist(cv, cl) <= 24)
        casos.append(d)

def resumen(C):
    if not C: return {}
    E = [c for c in C if c["encontrado"]]
    pct = lambda f, S: round(100 * sum(1 for c in S if f(c)) / max(1, len(S)), 2)
    return {"textos": len(C), "disenos": len({c["id"] for c in C}), "encontrados_%": pct(lambda c: c["encontrado"], C), "exactos_%": pct(lambda c: c["exacto"], C),
            "exactos_sin_mayusculas_%": pct(lambda c: c["exacto_may"], C), "CER": round(sum(c["errores"] for c in C) / max(1, sum(c["letras"] for c in C)), 4),
            "familia_%": pct(lambda c: c["fam_ok"], E), "grosor_%": pct(lambda c: c["wt_ok"], E), "cursiva_%": pct(lambda c: c["it_ok"], E),
            "cuerpo_5%_%": pct(lambda c: c["cuerpo_ok"], E), "interletraje_%": pct(lambda c: c["tracking_ok"], E), "color_%": pct(lambda c: c["color_ok"], E)}

out = {}
for parte in ("train", "holdout"):
    C = [c for c in casos if c["parte"] == parte and not c["girado"]]
    out[parte] = resumen(C)
    if CAT is not None: out[parte + "/en_catalogo"] = resumen([c for c in C if c["en_catalogo"]])
    out[parte + "/girados"] = resumen([c for c in casos if c["parte"] == parte and c["girado"]])
print(json.dumps(out, ensure_ascii=False, indent=1))
if sal: json.dump({"resumen": out, "casos": casos}, open(sal, "w"), ensure_ascii=False, indent=0)
