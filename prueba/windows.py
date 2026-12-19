"""Prueba de calidad de Recrear (ya no se compara con la app web: la referencia es la calidad propia, que solo puede subir).

1. Recreación de las 14 imágenes de prueba con `recrear`:
   - determinismo: la versión para cualquier PC (RECREAR_CPU_BASICA=1) da el mismo SVG, byte a byte, que la versión AVX2
     (y en una CPU con AVX2 tiene que ser esa la que recrea);
   - calidad frente a la línea base (prueba/linea-base.json): la nota de las formas editables no baja, el SVG no crece
     más de un 10 % y el tiempo no se dispara.
2. «Precisión máxima» (`recrear_pm`) en tres imágenes: 0 píxeles distintos pintada por la app y como SVG, y los píxeles que
   necesitan corrección no suben respecto a la línea base.
3. «Paquete editable (.zip)» (`recrear_zip`): sus 6 archivos, y su recreacion.svg es el mismo SVG que da `recrear`.

Uso: python prueba/windows.py CARPETA_BINARIOS SALIDA [--nueva-base]
Con --nueva-base escribe la línea base con lo medido (solo cuando una mejora se ha comprobado)."""
import hashlib, json, os, subprocess, sys, time, platform, zipfile

EXE = ".exe" if os.name == "nt" else ""
AQUI = os.path.dirname(os.path.abspath(__file__))
BIN, SAL = sys.argv[1], sys.argv[2]
NUEVA = "--nueva-base" in sys.argv
os.makedirs(SAL, exist_ok=True)
BASE_P = os.path.join(AQUI, "linea-base.json")
base = json.load(open(BASE_P, encoding="utf-8")) if os.path.exists(BASE_P) else {"recrear": {}, "precision_maxima": {}}
IMGS = sorted(f for f in os.listdir(os.path.join(AQUI, "imagenes")) if f.lower().endswith((".png", ".jpg", ".jpeg")))
PM = ["openmoji_castillo.png", "openmoji_cerebro.png", "openmoji_tortuga_contorno.png"]
avx = os.path.exists(os.path.join(BIN, "recrear-avx2" + EXE))
fallos, filas, nueva = [], [], {"recrear": {}, "precision_maxima": {}}


def sha(p):
    return hashlib.sha256(open(p, "rb").read()).hexdigest()


def correr(prog, img, out, entorno=None):
    t = time.time()
    p = subprocess.run([os.path.join(BIN, prog + EXE), img, out], capture_output=True, text=True, timeout=3600, env={**os.environ, **(entorno or {})})
    s = time.time() - t
    try:
        info = json.loads(p.stdout.strip().splitlines()[-1])
    except Exception:
        info = {}
    return p, s, info


def fallo(que, por):
    fallos.append(que)
    print("FALLO", que, "·", por, flush=True)


# 1. recrear: determinismo y calidad
for img in IMGS:
    ruta = os.path.join(AQUI, "imagenes", img)
    out = os.path.join(SAL, img + ".svg")
    out_b = os.path.join(SAL, img + ".basica.svg")
    p, s, info = correr("recrear", ruta, out)
    pb, sb, info_b = correr("recrear", ruta, out_b, {"RECREAR_CPU_BASICA": "1"})
    if p.returncode or pb.returncode or not os.path.exists(out) or not os.path.exists(out_b):
        fallo("recrear " + img, f"salida {p.returncode}/{pb.returncode} {p.stderr[-300:]} {pb.stderr[-300:]}"); continue
    if sha(out) != sha(out_b):
        fallo("determinismo " + img, "la versión para cualquier PC da otro SVG que la versión AVX2")
    if avx and info.get("cpu") != "avx2":
        # sin AVX2 en esta CPU se queda en la básica: no es un fallo
        print("  (sin AVX2 en esta CPU: recrea la versión básica)")
    if info_b.get("cpu") != "x86-64":
        fallo("cpu básica " + img, f"con RECREAR_CPU_BASICA recreó {info_b.get('cpu')}")
    m = {"nota": info.get("nota"), "piezas": info.get("piezas"), "svg_bytes": os.path.getsize(out), "segundos": round(s, 2)}
    nueva["recrear"][img] = m
    b = base["recrear"].get(img)
    estado = "OK   "
    if b and not NUEVA:
        if m["nota"] is None or m["nota"] < b["nota"] - 1e-9:
            fallo("calidad " + img, f"la nota de las formas bajó de {b['nota']} a {m['nota']}"); estado = "PEOR "
        if m["svg_bytes"] > b["svg_bytes"] * 1.10:
            fallo("tamaño " + img, f"el SVG creció de {b['svg_bytes']} a {m['svg_bytes']} bytes"); estado = "PEOR "
        if m["segundos"] > 3 * b["segundos"] + 5:
            fallo("tiempo " + img, f"{m['segundos']} s frente a {b['segundos']} s de la línea base"); estado = "LENTO"
        if estado == "OK   " and m["nota"] > b["nota"] + 1e-9:
            estado = "MEJOR"
    print(estado, "recrear", img, f"nota {m['nota']}", f"(base {b['nota']})" if b else "(sin base)", f"{m['svg_bytes']} B", f"{s:.1f} s", info.get("cpu", ""), flush=True)
    filas.append({"prueba": "recrear", "imagen": img, **m, "cpu": info.get("cpu"), "estado": estado.strip()})

# 2. precisión máxima: 1:1 y píxeles corregidos
for img in PM:
    out = os.path.join(SAL, img + ".pm.svg")
    p, s, info = correr("recrear_pm", os.path.join(AQUI, "imagenes", img), out)
    ok = p.returncode == 0 and info.get("nota_despues") == 100 and info.get("quedan") == 0 and info.get("quedan_svg") == 0
    if not ok:
        fallo("precisión máxima " + img, f"salida {p.returncode}, nota {info.get('nota_despues')}, quedan {info.get('quedan')}/{info.get('quedan_svg')} {p.stderr[-300:]}"); continue
    m = {"malos": info.get("malos"), "pixeles": info.get("pixeles"), "svg_bytes": os.path.getsize(out), "segundos": round(s, 2)}
    nueva["precision_maxima"][img] = m
    b = base["precision_maxima"].get(img)
    estado = "OK   "
    if b and not NUEVA:
        if m["pixeles"] > b["pixeles"]:
            fallo("corrección " + img, f"píxeles corregidos {b['pixeles']} → {m['pixeles']}"); estado = "PEOR "
        if m["segundos"] > 3 * b["segundos"] + 10:
            fallo("tiempo pm " + img, f"{m['segundos']} s frente a {b['segundos']} s"); estado = "LENTO"
        if estado == "OK   " and m["pixeles"] < b["pixeles"]:
            estado = "MEJOR"
    print(estado, "precisión máxima", img, f"0 px distintos, corregidos {m['pixeles']}", f"(base {b['pixeles']})" if b else "(sin base)", f"{s:.1f} s", flush=True)
    filas.append({"prueba": "precision_maxima", "imagen": img, **m, "estado": estado.strip()})

# 3. paquete editable
zout = os.path.join(SAL, "openmoji_castillo-recreacion.zip")
p = subprocess.run([os.path.join(BIN, "recrear_zip" + EXE), os.path.join(AQUI, "imagenes", "openmoji_castillo.png"), zout], capture_output=True, text=True, timeout=600)
esperados = ["recreacion.svg", "recreacion.html", "recrear_cairo.py", "plantilla.json", "escena.json", "recreacion-limpia.svg"]
zok = p.returncode == 0 and os.path.exists(zout)
if zok:
    z = zipfile.ZipFile(zout)
    nombres = z.namelist()
    zok = sorted(nombres) == sorted(esperados) and all(len(z.read(n)) > 0 for n in nombres)
    zok = zok and z.read("recreacion.svg") == open(os.path.join(SAL, "openmoji_castillo.png.svg"), "rb").read()
    if not zok: print("  archivos:", nombres)
print(("OK   " if zok else "FALLO"), "paquete editable (.zip)", flush=True)
if not zok: fallos.append("zip")

if NUEVA:
    json.dump(nueva, open(BASE_P, "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    print("línea base escrita en", BASE_P)
res = {"sistema": platform.platform(), "procesador": platform.processor(), "hilos": os.cpu_count(), "pruebas": len(filas) + 1,
       "fallos": fallos, "filas": filas}
json.dump(res, open(os.path.join(SAL, "resultados.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=1)
print(f"{len(filas) + 1 - len(fallos)} de {len(filas) + 1} bien")
sys.exit(1 if fallos else 0)
