"""Medida de FontAtlas: identidad exacta (familia+grosor+cursiva), texto exacto, y por qué falla (texto mal leído o fuente
equivocada con el texto bien), por parte (train/holdout) y condición. Uso: fa_eval.py MUESTRA.json RES.jsonl [var=af]"""
import json, sys, collections
M = {x["image_id"]: x for x in json.load(open(sys.argv[1]))}
var = sys.argv[3] if len(sys.argv) > 3 else "af"
R = {}
for l in open(sys.argv[2]):
    try: v = json.loads(l); R[v["id"]] = v
    except Exception: pass
def lev(a, b):
    if len(a) < len(b): a, b = b, a
    prev = list(range(len(b) + 1))
    for i, ca in enumerate(a):
        cur = [i + 1]
        for j, cb in enumerate(b): cur.append(min(prev[j + 1] + 1, cur[j] + 1, prev[j] + (ca != cb)))
        prev = cur
    return prev[-1]
tot = collections.defaultdict(lambda: collections.Counter())
conf = collections.Counter(); malos = []
for i, v in R.items():
    t = M[i]; rows = v.get(var) or []
    r = min(rows, key=lambda r: lev(r["text"], t["text"])) if rows else None
    txt = " ".join(x["text"] for x in rows) if len(rows) > 1 else (r["text"] if r else "")
    ok_txt = txt == t["text"]
    ok_fam = bool(r) and r["fam"] == t["font_family"]
    ok_id = ok_fam and r["wt"] == int(t["font_weight"]) and r["it"] == (t["italic"] == "true")
    for k in ("todo", t["parte"], t["condition"]):
        c = tot[k]; c["n"] += 1; c["id"] += ok_id; c["fam"] += ok_fam; c["txt"] += ok_txt
        c["id_si_txt"] += ok_id and ok_txt; c["n_txt"] += ok_txt
        c["cer"] += min(1.0, lev(txt, t["text"]) / max(1, len(t["text"])))
    if not ok_id:
        conf[(t["font_family"], r["fam"] if r else None)] += 1
        malos.append((i, t["font_family"], t["font_weight"], t["italic"], r["fam"] if r else None, r["wt"] if r else None, r["it"] if r else None, ok_txt, t["text"][:40], txt[:40]))
print(f"{'parte':10} {'n':>5} {'identidad':>9} {'familia':>8} {'texto':>7} {'id|texto':>9} {'CER':>6}")
for k in ("todo", "train", "holdout", "clean", "blur", "contrast", "rotation"):
    c = tot[k]
    if not c["n"]: continue
    print(f"{k:10} {c['n']:5} {100*c['id']/c['n']:8.1f}% {100*c['fam']/c['n']:7.1f}% {100*c['txt']/c['n']:6.1f}% {100*c['id_si_txt']/max(1,c['n_txt']):8.1f}% {c['cer']/c['n']:6.3f}")
if "-v" in sys.argv:
    print("\nconfusiones más repetidas:", conf.most_common(15))
    for m in malos[:60]: print(" ", m)
