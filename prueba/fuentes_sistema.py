# Prueba real de la fase 4 en Windows: ¿reconoce la app las fuentes instaladas (Calibri, Cambria, Arial…)?
# Uso: python prueba/fuentes_sistema.py DIR_IMAGENES RESULTADOS.jsonl [MINIMO_%]
# DIR_IMAGENES lo escribe genera_sistema (muestra.json con la verdad) y RESULTADOS.jsonl prueba_fontatlas
# (con RECREAR_SISTEMA=1). Cuenta familia, grosor y estilo exactos; las fuentes con letras idénticas entre sí no se
# pueden distinguir por la imagen y se listan aparte.
import json, os, sys
d, res = sys.argv[1], sys.argv[2]; minimo = float(sys.argv[3]) if len(sys.argv) > 3 else 60.0
m = {x["image_id"]: x for x in json.load(open(os.path.join(d, "muestra.json"), encoding="utf-8"))}
n = fam = ok = 0; filas = []
for l in open(res, encoding="utf-8"):
    v = json.loads(l); t = m.get(v["id"]);
    if not t: continue
    a = v["af"][0] if v.get("af") else None; n += 1
    f_ok = bool(a and a["fam"] == t["font_family"]); e_ok = bool(f_ok and a["wt"] == int(t["font_weight"]) and a["it"] == (t["italic"] == "true"))
    fam += f_ok; ok += e_ok
    filas.append({"id": v["id"], "verdad": [t["font_family"], int(t["font_weight"]), t["italic"] == "true"], "app": a and [a["fam"], a["wt"], a["it"]], "texto": a and a["text"], "exacta": e_ok})
r = {"casos": n, "familia": fam, "exacta": ok, "pct_exacta": round(100 * ok / max(n, 1), 2), "filas": filas}
json.dump(r, open(os.path.join(d, "resultado.json"), "w", encoding="utf-8"), indent=1, ensure_ascii=False)
print(f"casos {n}  familia {fam}  exacta {ok} ({r['pct_exacta']} %)")
for f in filas:
    if not f["exacta"]: print("  no:", f["verdad"], "->", f["app"])
if n == 0 or r["pct_exacta"] < minimo: sys.exit(1)
