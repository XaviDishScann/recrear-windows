# Prueba real de la fase 4 en Windows: ¿reconoce la app las fuentes instaladas (Calibri, Cambria, Arial…)?
# Uso: python prueba/fuentes_sistema.py DIR_IMAGENES RESULTADOS.jsonl [MINIMO_%]
# DIR_IMAGENES lo escribe genera_sistema (muestra.json con la verdad) y RESULTADOS.jsonl prueba_fontatlas
# (con RECREAR_SISTEMA=1). Cuenta familia, grosor y estilo exactos, y además «idéntica»: la exacta o una gemela
# (otra cara instalada que dibuja esa línea igual píxel a píxel; genera_sistema las anota). Una gemela no se puede
# distinguir por la imagen, pero la recreación con ella sale idéntica. El mínimo se aplica a la exacta.
import json, os, sys
d, res = sys.argv[1], sys.argv[2]; minimo = float(sys.argv[3]) if len(sys.argv) > 3 else 60.0
m = {x["image_id"]: x for x in json.load(open(os.path.join(d, "muestra.json"), encoding="utf-8"))}
n = fam = ok = ide = 0; filas = []
for l in open(res, encoding="utf-8"):
    v = json.loads(l); t = m.get(v["id"]);
    if not t: continue
    a = v["af"][0] if v.get("af") else None; n += 1
    f_ok = bool(a and a["fam"] == t["font_family"]); e_ok = bool(f_ok and a["wt"] == int(t["font_weight"]) and a["it"] == (t["italic"] == "true"))
    gem = [[g[0], int(g[1]), bool(g[2])] for g in t.get("gemelas", [])]
    i_ok = e_ok or bool(a and [a["fam"], a["wt"], a["it"]] in gem)
    par = {(x[0], int(x[1]), bool(x[2])): x[3] for x in t.get("parecidas", [])}
    dif = 0.0 if i_ok else (par.get((a["fam"], a["wt"], a["it"])) if a else None)
    fam += f_ok; ok += e_ok; ide += i_ok
    filas.append({"id": v["id"], "verdad": [t["font_family"], int(t["font_weight"]), t["italic"] == "true"], "app": a and [a["fam"], a["wt"], a["it"]], "texto": a and a["text"], "exacta": e_ok, "identica": i_ok, "gemelas": gem, "pct_pixeles_distintos": None if dif is None else round(100 * dif, 3)})
r = {"casos": n, "familia": fam, "exacta": ok, "pct_exacta": round(100 * ok / max(n, 1), 2), "identica": ide, "pct_identica": round(100 * ide / max(n, 1), 2), "filas": filas}
json.dump(r, open(os.path.join(d, "resultado.json"), "w", encoding="utf-8"), indent=1, ensure_ascii=False)
print(f"casos {n}  familia {fam}  exacta {ok} ({r['pct_exacta']} %)  idéntica en píxeles {ide} ({r['pct_identica']} %)")
for f in filas:
    if not f["exacta"]:
        d = f["pct_pixeles_distintos"]
        extra = "" if f["identica"] else (f", {d} % de píxeles distintos" if d is not None else ", más de un 2 % de píxeles distintos o de otro tamaño")
        print("  gemela:" if f["identica"] else "  no:", f["verdad"], "->", f["app"], f"({len(f['gemelas'])} gemelas{extra})")
print("RESUMEN_JSON", json.dumps({k: r[k] for k in ("casos", "familia", "exacta", "identica")} | {"no": [[f["verdad"], f["app"], f["pct_pixeles_distintos"]] for f in filas if not f["identica"]]}, ensure_ascii=True))
if n == 0 or r["pct_exacta"] < minimo: sys.exit(1)
