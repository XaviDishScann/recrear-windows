"""Mide la batería de cifras (cifras_generar.py) con boe_medir.py y añade lo que importa en ella: la familia con sus
clones de métrica (Arimo = Liberation Sans = Arial = Helvetica; Tinos = Liberation Serif = Times New Roman; Cousine =
Liberation Mono; Carlito = Calibri; Caladea = Cambria: dibujan las cifras igual), por familia, por pista y por parte, y
las líneas cuyo texto cambió (una cifra de menos o un «|» de más).
Uso: python3 -I cifras_medir.py MUESTRA.json RESULTADOS.jsonl [--detalle]"""
import json, os, subprocess, sys, tempfile
from collections import defaultdict

M, R = sys.argv[1], sys.argv[2]
aqui = os.path.dirname(os.path.abspath(__file__))
CLONES = [{"Arimo", "Liberation Sans", "Arial", "Helvetica"}, {"Tinos", "Liberation Serif", "Times New Roman"}, {"Cousine", "Liberation Mono"},
          {"Carlito", "Calibri"}, {"Caladea", "Cambria"}]
def igual(a, b): return a == b or any(a in c and b in c for c in CLONES)

with tempfile.TemporaryDirectory() as d:
    sal = os.path.join(d, "casos.json")
    subprocess.run([sys.executable, "-I", os.path.join(aqui, "boe_medir.py"), M, R, "--salida", sal], capture_output=True, text=True, check=True)
    casos = json.load(open(sal))["casos"]
paginas = {m["image_id"]: m for m in json.load(open(M))}
cifras = lambda t: sum(ch.isalpha() for ch in t) <= 1 and sum(ch.isdigit() for ch in t) >= 2
out = {}
for pista in ("limpia", "digital"):
    for parte in ("train", "holdout"):
        C = [c for c in casos if c["pista"] == pista and c["parte"] == parte and cifras(c["verdad"])]
        if not C: continue
        E = [c for c in C if c["encontrada"]]
        fam = lambda S: round(100 * sum(igual(c["fam"], paginas[c["id"]]["familia"]) for c in S) / max(1, len(S)), 1)
        por = defaultdict(list)
        for c in E: por[paginas[c["id"]]["familia"]].append(c)
        out[f"{pista}/{parte}"] = {"lineas": len(C), "encontradas_%": round(100 * len(E) / len(C), 1), "exactas_%": round(100 * sum(c["exacta"] for c in C) / len(C), 1),
            "familia_%": fam(E), "familia_exacta_%": round(100 * sum(c["fam_ok"] for c in E) / max(1, len(E)), 1),
            "grosor_%": round(100 * sum(c["wt_ok"] for c in E) / max(1, len(E)), 1),
            "cuerpo_5%_%": round(100 * sum(c["cuerpo_err"] < 0.05 for c in E) / max(1, len(E)), 1), "cuerpo_10%_%": round(100 * sum(c["cuerpo_err"] < 0.10 for c in E) / max(1, len(E)), 1),
            "por_familia": {f: f"{fam(S)} % ({len(S)})" for f, S in sorted(por.items())},
            "elegidas": dict(sorted(((f, n) for f, n in __import__("collections").Counter(c["fam"] for c in E).items()), key=lambda x: -x[1])[:8])}
print(json.dumps(out, ensure_ascii=False, indent=1))
if "--detalle" in sys.argv:
    for c in casos:
        if cifras(c["verdad"]) and (not c["exacta"]): print(f"  {c['id']}: «{c['verdad']}» → «{c['leido']}»")
