"""Prueba real en Windows: recrea las 14 imágenes de la REGLA 0 y pasa «Precisión máxima» a tres.
Cada SVG tiene que ser byte a byte el mismo que da la app web (REGLA 0) y que da Linux (precisión máxima)."""
import hashlib, json, os, subprocess, sys, time, platform

AQUI = os.path.dirname(os.path.abspath(__file__))
BIN = sys.argv[1]
SAL = sys.argv[2]
os.makedirs(SAL, exist_ok=True)

def lista(n):
    d = {}
    for l in open(os.path.join(AQUI, n), encoding="utf-8"):
        h, f = l.split()
        d[f] = h
    return d

def sha(p):
    return hashlib.sha256(open(p, "rb").read()).hexdigest()

fallos, filas = [], []
for prog, ref, extra in (("recrear", "regla0-sha256.txt", ""), ("recrear_pm", "precision-maxima-sha256.txt", ".pm")):
    for svg, h in sorted(lista(ref).items()):
        img = os.path.join(AQUI, "imagenes", svg[:-4])
        out = os.path.join(SAL, svg[:-4] + extra + ".svg")
        t = time.time()
        p = subprocess.run([os.path.join(BIN, prog + ".exe"), img, out], capture_output=True, text=True, timeout=3600)
        s = time.time() - t
        ok = p.returncode == 0 and os.path.exists(out) and sha(out) == h
        info = {}
        try:
            info = json.loads(p.stdout.strip().splitlines()[-1])
        except Exception:
            pass
        if prog == "recrear_pm":
            ok = ok and info.get("nota_despues") == 100 and info.get("quedan") == 0 and info.get("quedan_svg") == 0
        filas.append({"programa": prog, "imagen": svg[:-4], "igual": ok, "segundos": round(s, 2), "salida": p.returncode,
                      "nota": info.get("nota_txt", info.get("nota_despues")), "error": p.stderr[-400:]})
        print(("OK   " if ok else "FALLO"), prog, svg[:-4], f"{s:.1f} s", flush=True)
        if not ok:
            fallos.append(svg)

res = {"sistema": platform.platform(), "procesador": platform.processor(), "hilos": os.cpu_count(),
       "pruebas": len(filas), "iguales": len(filas) - len(fallos), "filas": filas}
json.dump(res, open(os.path.join(SAL, "resultados.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=1)
print(f"{len(filas) - len(fallos)} de {len(filas)} iguales")
sys.exit(1 if fallos else 0)
