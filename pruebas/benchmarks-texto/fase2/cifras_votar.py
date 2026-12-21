"""La votación de la familia de las líneas sin letras (fuente_de_lo_corto en codigo/texto/src/doc.rs), rehecha aparte con
lo que vuelca la app con RECREAR_CORTO_VOLCADO (las medidas de cada familia candidata en cada línea de la muestra, en su
grosor normal y en negrita): así se comparan medidas y reglas sin volver a leer las páginas.
Uso: python3 -I cifras_votar.py MUESTRA.json VOLCADO.jsonl... [--parte train]
Para cada medida (abs: la diferencia a secas; rel: partida por lo que pesan tinta y dibujo; borrosa: con las dos
desenfocadas) y con o sin las preferencias de la app, dice en cuántas páginas gana la familia de verdad (o un clon de
métrica: Arimo = Liberation Sans = Arial…) y en cuántas acierta el grosor."""
import json, sys
from collections import Counter, defaultdict

args = [a for a in sys.argv[1:] if not a.startswith("--")]
parte = sys.argv[sys.argv.index("--parte") + 1] if "--parte" in sys.argv else "train"
if parte in args: args.remove(parte)
M = [m for m in json.load(open(args[0])) if m["parte"] == parte]
CLONES = [{"Arimo", "Liberation Sans", "Arial", "Helvetica"}, {"Tinos", "Liberation Serif", "Times New Roman"}, {"Cousine", "Liberation Mono"},
          {"Carlito", "Calibri"}, {"Caladea", "Cambria"}]
def igual(a, b): return a == b or any(a in c and b in c for c in CLONES)
norm = lambda t: "".join(t.split())

vol = [json.loads(l) for f in args[1:] for l in open(f) if l.strip()]
# cada volcado, con su página: mismas medidas y la mayor parte de sus textos en la verdad
def pagina(v):
    mejor, nm = None, 0.0
    for m in M:
        if (m["w"], m["h"]) != (v["w"], v["h"]): continue
        ver = {norm(l["texto"]) for l in m["lineas"]}; t = [norm(x) for x in v["cortas"]]
        n = sum(x in ver for x in t) / max(1, len(t))
        if n > nm: mejor, nm = m, n
    return mejor if nm >= 0.3 else None

K = {"abs": 1, "rel": 2, "borrosa": 3}
def previa_app(n, principal):
    if principal == n: return 0.7
    if n in ("Arimo", "Liberation Sans", "Arial", "Helvetica"): return 0.8
    if n in ("Carlito", "Calibri", "Tinos", "Liberation Serif", "Times New Roman", "Segoe UI"): return 0.9
    return 1.0

def votar(v, medida, previa, agrega="media"):
    cand = v["cand"]; k = K[medida]
    notas = []
    for j, n in enumerate(cand):
        s, c = 0.0, 0
        for l in v["lineas"]:
            vals = [x[k] for x in l["normal"] if x]
            if not vals: continue
            mejor = max(min(vals), 1e-12); x = l["normal"][j]
            if agrega == "media": s += (x[k] / mejor) if x else 3.0
            else: s += (sorted(vals).index(x[k]) + 1 if x else len(cand))
            c += 1
        if c: notas.append((s / c * previa(n), j))
    if not notas: return None, None
    notas.sort(); j = notas[0][1]
    sn = sum(l["normal"][j][k] if l["normal"][j] else 1e9 for l in v["lineas"])
    sb = sum(l["negrita"][j][k] if l["negrita"][j] else 1e9 for l in v["lineas"])
    wn = next((l["normal"][j][0] for l in v["lineas"] if l["normal"][j]), 400); wb = next((l["negrita"][j][0] for l in v["lineas"] if l["negrita"][j]), 700)
    return cand[j], (wb if wb != wn and sb < 0.95 * sn else wn)

paginas = [(v, pagina(v)) for v in vol]
sin = sum(1 for _, m in paginas if m is None)
paginas = [(v, m) for v, m in paginas if m is not None]
print(f"{len(paginas)} volcados con su página ({sin} sin ella), parte {parte}")
for agrega in ("media", "puesto"):
    for medida in ("abs", "rel", "borrosa"):
        for nombre, previa in (("con preferencias", None), ("sin preferencias", lambda n: 1.0)):
            ok = Counter(); fallos = Counter(); pista_ok = defaultdict(lambda: [0, 0])
            for v, m in paginas:
                principal = max(v["letras"], key=lambda x: x[1])[0] if v["letras"] else None
                pv = previa or (lambda n, p=principal: previa_app(n, p))
                fam, wt = votar(v, medida, pv, agrega)
                if fam is None: continue
                a = igual(fam, m["familia"]); ok["fam"] += a; ok["n"] += 1; ok["wt"] += (wt == m["grosor"]); ok["ambos"] += a and wt == m["grosor"]
                pista_ok[m["pista"]][0] += a; pista_ok[m["pista"]][1] += 1
                if not a: fallos[f"{m['familia']}→{fam}"] += 1
            n = max(1, ok["n"])
            print(f"  {agrega:6s} {medida:7s} {nombre:17s}: familia {100 * ok['fam'] / n:5.1f} %  grosor {100 * ok['wt'] / n:5.1f} %  las dos {100 * ok['ambos'] / n:5.1f} %  "
                  f"({', '.join(f'{p} {a}/{b}' for p, (a, b) in sorted(pista_ok.items()))})  fallos: {dict(fallos.most_common(6))}")
