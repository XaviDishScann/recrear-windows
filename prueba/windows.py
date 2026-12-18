"""Prueba real en Windows: recrea las 14 imágenes de la app web en Chrome y pasa «Precisión máxima» a tres.
Cada SVG tiene que ser byte a byte el mismo que da la app web (app web en Chrome) y que da Linux (precisión máxima)."""
import hashlib, json, os, subprocess, sys, time, platform
EXE = ".exe" if os.name == "nt" else ""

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
# La segunda pasada fuerza las funciones matemáticas para CPU sin AVX2: tiene que dar los mismos bits.
for prog, ref, extra, entorno in (("recrear", "app-web-sha256.txt", "", {}),
                                  ("recrear", "app-web-sha256.txt", ".basica", {"RECREAR_CPU_BASICA": "1"}),
                                  ("recrear_pm", "precision-maxima-sha256.txt", ".pm", {})):
    for svg, h in sorted(lista(ref).items()):
        img = os.path.join(AQUI, "imagenes", svg[:-4])
        out = os.path.join(SAL, svg[:-4] + extra + ".svg")
        t = time.time()
        p = subprocess.run([os.path.join(BIN, prog + EXE), img, out], capture_output=True, text=True, timeout=3600, env={**os.environ, **entorno})
        s = time.time() - t
        ok = p.returncode == 0 and os.path.exists(out) and sha(out) == h
        info = {}
        try:
            info = json.loads(p.stdout.strip().splitlines()[-1])
        except Exception:
            pass
        if prog == "recrear":
            # Si está la versión AVX2 al lado y la CPU la admite, tiene que ser ella la que recrea; con RECREAR_CPU_BASICA, la otra.
            avx = os.path.exists(os.path.join(BIN, "recrear-avx2" + EXE))
            ok = ok and info.get("cpu") == ("x86-64" if entorno or not avx else info.get("cpu"))
        if prog == "recrear_pm":
            ok = ok and info.get("nota_despues") == 100 and info.get("quedan") == 0 and info.get("quedan_svg") == 0
        filas.append({"programa": prog + (" (cpu básica)" if entorno else ""), "imagen": svg[:-4], "igual": ok, "segundos": round(s, 2), "salida": p.returncode,
                      "nota": info.get("nota_txt", info.get("nota_despues")), "cpu": info.get("cpu"), "error": p.stderr[-400:]})
        print(("OK   " if ok else "FALLO"), prog + (" (cpu básica)" if entorno else ""), svg[:-4], f"{s:.1f} s", info.get("cpu", ""), flush=True)
        if not ok:
            fallos.append(svg)

# «Descargar todo (.zip)»: los mismos archivos que da la app web (plantilla.json sin su hora de creación)
import re, zipfile
zref = lista("zip-castillo-sha256.txt")
zout = os.path.join(SAL, "openmoji_castillo-recreacion.zip")
p = subprocess.run([os.path.join(BIN, "recrear_zip" + EXE), os.path.join(AQUI, "imagenes", "openmoji_castillo.png"), zout], capture_output=True, text=True, timeout=600)
zok = p.returncode == 0 and p.stdout.strip() == "openmoji_castillo-recreacion.zip"
if not zok: print("  salida:", p.returncode, repr(p.stdout[-200:]), p.stderr[-400:])
if zok:
    z = zipfile.ZipFile(zout)
    zok = z.namelist() == list(zref)
    if not zok: print("  nombres:", z.namelist())
    for n in z.namelist():
        b = z.read(n)
        if n == "plantilla.json": b = re.sub(rb'"created": "[^"]*"', b"", b)
        if hashlib.sha256(b).hexdigest() != zref.get(n):
            zok = False
            print("  distinto:", n, len(b), "bytes,", b.count(b"\r\n"), "finales de línea CRLF")
filas.append({"programa": "recrear_zip", "imagen": "openmoji_castillo.png", "igual": zok, "segundos": None, "salida": p.returncode, "nota": None, "error": p.stderr[-400:]})
print(("OK   " if zok else "FALLO"), "recrear_zip openmoji_castillo.png", flush=True)
if not zok: fallos.append("zip")

res = {"sistema": platform.platform(), "procesador": platform.processor(), "hilos": os.cpu_count(),
       "pruebas": len(filas), "iguales": len(filas) - len(fallos), "filas": filas}
json.dump(res, open(os.path.join(SAL, "resultados.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=1)
print(f"{len(filas) - len(fallos)} de {len(filas)} iguales")
sys.exit(1 if fallos else 0)
