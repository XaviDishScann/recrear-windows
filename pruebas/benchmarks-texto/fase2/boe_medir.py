"""BOE-ES (fase 2): lo que lee «Editar texto» en cada página (prueba_fontatlas: texto, fuente, grosor, cursiva, cuerpo y
sitio de cada línea) frente a la verdad sacada del PDF.
Uso: python3 -I boe_medir.py MUESTRA.json RES.jsonl [--salida X.json]
Cada línea de la verdad se empareja con las líneas leídas que caen en su caja (el centro vertical de la leída dentro
de la caja y algo de solape horizontal); varias leídas en la misma línea de la verdad se juntan de izquierda a
derecha. Cada leída tiene un solo dueño: la línea de la verdad con el centro vertical más cercano (con fuentes de
interlineado alto, como Open Sans, las cajas de la verdad se solapan y una leída contaba en dos líneas). Medidas, por pista (limpia, digital) y parte (entrenamiento, reserva):
  - encontradas: líneas de la verdad con alguna línea leída encima;
  - exactas: líneas leídas exactamente (espacios aparte) y CER (errores de letra / letras de la verdad) del texto entero;
  - fuente: familia exacta (Arimo), grosor exacto (400/700), cursiva, y cuerpo con menos del 5 % de error;
  - sitio: error del comienzo de la línea (px), mediana;
  - escala horizontal: la medida a menos de 0,03 de la del PDF (1 en casi todas las líneas).
Las líneas con escala horizontal (el ministerio al 62,5 %, tablas al 85 %) cuentan para el texto, pero su fuente se mide
aparte («escaladas»): sin escala horizontal ninguna fuente puede ser Arimo y dibujar como ella."""
import json, sys, unicodedata
import numpy as np

args = [a for a in sys.argv[1:] if not a.startswith("--")]
sal = sys.argv[sys.argv.index("--salida") + 1] if "--salida" in sys.argv else None
if sal in args: args.remove(sal)
M = {x["image_id"]: x for x in json.load(open(args[0]))}
R = {}
for l in open(args[1]):
    try: v = json.loads(l); R[v["id"]] = v
    except Exception: pass

def norm(s): return " ".join(unicodedata.normalize("NFC", s).split())
def lev(a, b):
    if len(a) < len(b): a, b = b, a
    prev = list(range(len(b) + 1))
    for i, ca in enumerate(a):
        cur = [i + 1]
        for j, cb in enumerate(b): cur.append(min(prev[j + 1] + 1, cur[j] + 1, prev[j] + (ca != cb)))
        prev = cur
    return prev[-1]

def caja_leida(r):
    """La caja de una línea leída: del comienzo al final de su ancho en la línea base, del alto de las mayúsculas a los
    descendentes (como la de pdfplumber, que va de la altura del cuerpo)."""
    x, y, w, s, a = r["x"], r["y"], max(r.get("w", 0.0), 1.0), r["size"], r.get("ang", 0.0)
    c, sn = np.cos(a), np.sin(a)
    pts = [(x + c * u - sn * v, y + sn * u + c * v) for u in (0, w) for v in (-0.8 * s, 0.2 * s)]
    xs, ys = [p[0] for p in pts], [p[1] for p in pts]
    return [min(xs), min(ys), max(xs), max(ys)]

def desgirar(x, y, giro, w, h):
    """Un punto de la imagen girada (la pista digital gira la página alrededor de su centro, como PIL) en la página sin
    girar, donde están las cajas de la verdad."""
    t = np.radians(-giro); cx, cy = w / 2, h / 2
    return cx + (x - cx) * np.cos(t) + (y - cy) * np.sin(t), cy - (x - cx) * np.sin(t) + (y - cy) * np.cos(t)

def caja_desgirada(r, giro, w, h):
    """La caja de una línea leída en la página sin girar (y su comienzo)."""
    x, y, ww, s, a = r["x"], r["y"], max(r.get("w", 0.0), 1.0), r["size"], r.get("ang", 0.0)
    c, sn = np.cos(a), np.sin(a)
    pts = [desgirar(x + c * u - sn * v, y + sn * u + c * v, giro, w, h) for u in (0, ww) for v in (-0.8 * s, 0.2 * s)]
    return [min(p[0] for p in pts), min(p[1] for p in pts), max(p[0] for p in pts), max(p[1] for p in pts)], desgirar(x, y, giro, w, h)[0]

casos = []
for i, t in M.items():
    v = R.get(i)
    if v is None: continue
    # las leídas, en la página sin girar (la pista digital lleva un giro): ahí están las cajas de la verdad
    if t.get("giro"): leidas = [(lambda cx: (cx[0], dict(r, x=cx[1])))(caja_desgirada(r, t["giro"], t["w"], t["h"])) for r in (v.get("af") or [])]
    else: leidas = [(caja_leida(r), r) for r in (v.get("af") or [])]
    def cabe(c, b):
        hb = b[3] - b[1]
        return b[1] - 0.3 * hb <= (c[1] + c[3]) / 2 <= b[3] + 0.3 * hb and min(c[2], b[2]) - max(c[0], b[0]) > 0.3 * min(c[2] - c[0], b[2] - b[0])
    # el dueño de cada leída: de las líneas de la verdad donde cabe, la de centro vertical más cercano
    dueno = {}
    for k, (c, r) in enumerate(leidas):
        cand = [(abs((c[1] + c[3]) / 2 - (lt["caja"][1] + lt["caja"][3]) / 2), j) for j, lt in enumerate(t["lineas"]) if cabe(c, lt["caja"])]
        if cand: dueno[k] = min(cand)[1]
    for j, lt in enumerate(t["lineas"]):
        b = lt["caja"]; x0v = b[0]
        mias = [leidas[k] for k in range(len(leidas)) if dueno.get(k) == j]
        mias.sort(key=lambda m: m[0][0])
        texto = norm(" ".join(r["text"] for _, r in mias))
        ver = norm(lt["texto"])
        d = {"id": i, "pista": t["pista"], "parte": t["parte"], "encontrada": bool(mias), "exacta": texto == ver, "escalada": abs(lt.get("escala_h", 1.0) - 1.0) > 0.02,
             "errores": lev(texto.replace(" ", ""), ver.replace(" ", "")), "letras": len(ver.replace(" ", "")), "verdad": ver, "leido": texto}
        if mias:
            # la leída que más tapa la línea da la fuente
            _, r = max(mias, key=lambda m: min(m[0][2], b[2]) - max(m[0][0], b[0]))
            d.update(fam=r["fam"], fam_ok=r["fam"] == lt["fuente"], wt_ok=r["wt"] == lt["grosor"], it_ok=bool(r["it"]) == lt["cursiva"],
                     esc_ok=abs(r.get("esc", 1.0) - lt.get("escala_h", 1.0)) < 0.03,
                     cuerpo_err=abs(r["size"] - lt["cuerpo"]) / lt["cuerpo"], x_err=abs(min(m[1]["x"] for m in mias) - x0v))
        casos.append(d)

def resumen(C):
    n = len(C)
    if not n: return {}
    E = [c for c in C if c["encontrada"] and not c["escalada"]]
    Es = [c for c in C if c["encontrada"] and c["escalada"]]
    pct = lambda f, S: round(100 * sum(1 for c in S if f(c)) / max(1, len(S)), 2)
    return {"lineas": n, "paginas": len({c["id"] for c in C}), "encontradas_%": pct(lambda c: c["encontrada"], C), "exactas_%": pct(lambda c: c["exacta"], C),
            "CER": round(sum(c["errores"] for c in C) / max(1, sum(c["letras"] for c in C)), 4),
            "familia_%": pct(lambda c: c["fam_ok"], E), "grosor_%": pct(lambda c: c["wt_ok"], E), "cursiva_%": pct(lambda c: c["it_ok"], E),
            "cuerpo_5%_%": pct(lambda c: c["cuerpo_err"] < 0.05, E), "x_err_mediana_px": round(float(np.median([c["x_err"] for c in E])), 2) if E else None,
            "escala_h_%": pct(lambda c: c["esc_ok"], E),
            "escaladas": {"lineas": len(Es), "familia_%": pct(lambda c: c["fam_ok"], Es), "escala_h_%": pct(lambda c: c["esc_ok"], Es), "grosor_%": pct(lambda c: c["wt_ok"], Es), "cuerpo_5%_%": pct(lambda c: c["cuerpo_err"] < 0.05, Es)} if Es else None}

out = {}
for pista in ("limpia", "digital"):
    for parte in ("train", "holdout"):
        out[f"{pista}/{parte}"] = resumen([c for c in casos if c["pista"] == pista and c["parte"] == parte])
print(json.dumps(out, ensure_ascii=False, indent=1))
if sal: json.dump({"resumen": out, "casos": casos}, open(sal, "w"), ensure_ascii=False, indent=0)
