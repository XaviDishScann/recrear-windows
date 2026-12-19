"""Prueba real de la fase 3 en Windows.
1. Motor anterior: para las 14 imágenes, la escena (resumen, JSON, SVG, SVG completo, SVG limpio y script Python) tiene que
   ser byte a byte la misma que da la app web en Chrome 153 (huellas en motor-anterior-sha256.txt).
2. Recreación 1:1 (motor fiel y motor anterior): la app recrea cada imagen y el SVG que exporta, pintado de nuevo por la app y por un renderizador
   independiente (resvg), tiene que dar 0 píxeles distintos del original.
3. Formatos de la app de escritorio (prueba/formatos): cada archivo se abre y su recreación es 1:1, igual que en 2.
Uso: python prueba/fase3.py CARPETA_NUCLEO CARPETA_APP SALIDA"""
import hashlib, os, subprocess, sys, json
EXE = ".exe" if os.name == "nt" else ""
AQUI = os.path.dirname(os.path.abspath(__file__))
NUC, APP, SAL = sys.argv[1:4]
os.makedirs(SAL, exist_ok=True)
imgs = sorted(os.path.join(AQUI, "imagenes", f) for f in os.listdir(os.path.join(AQUI, "imagenes")))
imgs += [os.path.join(AQUI, "fase3", f) for f in ("punto_1x1.png", "castillo_foto.jpg")]
lista = os.path.join(SAL, "lista.txt")
open(lista, "w", encoding="utf-8").write("\n".join(i for i in imgs if "imagenes" in i) + "\n")
fallos = []

# 1. motor anterior frente a Chrome
ref = {}
for l in open(os.path.join(AQUI, "motor-anterior-sha256.txt"), encoding="utf-8"):
    h, f = l.split()
    ref[f] = h
d = os.path.join(SAL, "anterior")
p = subprocess.run([os.path.join(NUC, "sonda_escena" + EXE), lista, os.path.join(SAL, "anterior.tsv"), d], capture_output=True, text=True, timeout=7200)
if p.returncode: fallos.append("sonda_escena"); print("FALLO sonda_escena", p.returncode, p.stderr[-500:])
lineas = {}
for l in open(os.path.join(SAL, "anterior.tsv"), encoding="utf-8"):
    c = l.rstrip("\n").split("\t")
    lineas[c[0]] = "\t".join([c[0]] + c[2:])  # sin la columna del tiempo
for f, h in sorted(ref.items()):
    if f.endswith(".linea"):
        n = f[:-6]; got = hashlib.sha256(lineas.get(n, "").encode()).hexdigest()
    else:
        q = os.path.join(d, f); got = hashlib.sha256(open(q, "rb").read()).hexdigest() if os.path.exists(q) else "falta"
    ok = got == h
    if not ok: fallos.append(f)
    print(("OK   " if ok else "FALLO"), "motor anterior", f, flush=True)

# 2. 1:1 (modo exacto de la app), con el motor fiel y con el anterior: lienzo, SVG pintado por la app y SVG pintado por resvg
lista2 = os.path.join(SAL, "lista_1a1.txt")
open(lista2, "w", encoding="utf-8").write("\n".join(imgs) + "\n")
for motor in ("fiel", "anterior"):
    tsv = os.path.join(SAL, "uno_a_uno.tsv" if motor == "fiel" else "uno_a_uno_anterior.tsv")
    p = subprocess.run([os.path.join(APP, "prueba_1a1" + EXE), lista2, tsv, "exacta", motor], capture_output=True, text=True, timeout=7200)
    if p.returncode: fallos.append("prueba_1a1 " + motor); print("FALLO prueba_1a1", motor, p.returncode, p.stderr[-500:])
    filas = [l.rstrip("\n").split("\t") for l in open(tsv, encoding="utf-8")][1:] if os.path.exists(tsv) else []
    for c in filas:
        ok = len(c) > 8 and c[6] == "0" and c[7] == "0" and c[8] == "0"
        if not ok: fallos.append(motor + " " + c[0])
        print(("OK   " if ok else "FALLO"), "1:1", motor, c[0], "motor usado", c[3] if len(c) > 3 else "?", "distintos (lienzo, svg, resvg):", c[6:9], f"{c[9]} ms" if len(c) > 9 else "", flush=True)
    if len(filas) != len(imgs): fallos.append("faltan filas 1:1 " + motor); print("FALLO: 1:1", motor, "dio", len(filas), "filas de", len(imgs))
# 3. Formatos de la app de escritorio (prueba/formatos: WebP, GIF, BMP, ICO, SVG y PDF): se abren y la recreación es 1:1
fdir = os.path.join(AQUI, "formatos")
fmts = sorted(os.path.join(fdir, f) for f in os.listdir(fdir) if not f.endswith(".py")) if os.path.isdir(fdir) else []
if fmts:
    lista3 = os.path.join(SAL, "lista_formatos.txt")
    open(lista3, "w", encoding="utf-8").write("\n".join(fmts) + "\n")
    tsv = os.path.join(SAL, "uno_a_uno_formatos.tsv")
    p = subprocess.run([os.path.join(APP, "prueba_1a1" + EXE), lista3, tsv, "exacta", "fiel"], capture_output=True, text=True, timeout=7200)
    if p.returncode: fallos.append("prueba_1a1 formatos"); print("FALLO prueba_1a1 formatos", p.returncode, p.stderr[-500:])
    filas = [l.rstrip("\n").split("\t") for l in open(tsv, encoding="utf-8")][1:] if os.path.exists(tsv) else []
    for c in filas:
        ok = len(c) > 8 and c[3] != "no_abre" and c[6] == "0" and c[7] == "0" and c[8] == "0"
        if not ok: fallos.append("formato " + c[0])
        print(("OK   " if ok else "FALLO"), "formato", c[0], f"{c[1]}x{c[2]}" if len(c) > 2 else "", "motor usado", c[3] if len(c) > 3 else "?",
              "distintos (lienzo, svg, resvg):", c[6:9], c[11] if len(c) > 11 and c[3] == "no_abre" else "", flush=True)
    if len(filas) != len(fmts): fallos.append("faltan filas formatos"); print("FALLO: formatos dio", len(filas), "filas de", len(fmts))
n = len(ref) + 2 * len(imgs) + len(fmts)
print(f"{n - len(fallos)} de {n} correctas")
sys.exit(1 if fallos else 0)
