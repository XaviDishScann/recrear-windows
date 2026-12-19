"""Prueba real de la fase 5 (GPU): en Windows con la gráfica que haya (en GitHub, WARP de Direct3D 12, emulada).
1. gpu_info: qué gráfica encuentra y si pasa la comprobación de arranque contra la CPU.
2. «Precisión máxima» con las comparaciones en la GPU (recrear_pm_gpu) sobre las 3 imágenes de siempre: el SVG tiene que
   ser byte a byte el de la misma herramienta en la CPU, con trozos normales y con trozos pequeños (cruza bordes).
3. La corrección del motor anterior (exacta_robusta) con la máscara de la GPU: los mismos tramos que con la CPU.
Uso: python prueba/gpu.py carpeta_de_binarios salida"""
import hashlib, json, os, subprocess, sys, time
EXE = ".exe" if os.name == "nt" else ""
AQUI = os.path.dirname(os.path.abspath(__file__))
BIN, SAL = sys.argv[1], sys.argv[2]
os.makedirs(SAL, exist_ok=True)
ent = {**os.environ, "RECREAR_GPU_SOFTWARE": "1", "RECREAR_GPU_MIN_PX": "0"}
fallos = 0
p = subprocess.run([os.path.join(BIN, "gpu_info" + EXE)], capture_output=True, text=True, env=ent, timeout=600)
print("gpu_info:", p.stdout.strip(), p.stderr[-300:])
try:
    info = json.loads(p.stdout.strip().splitlines()[-1])
except Exception:
    info = {}
if not info.get("gpu"):
    print("FALLO sin gráfica"); sys.exit(1)
if not info.get("autoprueba"):
    print("FALLO autoprueba"); fallos += 1
# la referencia es la misma herramienta sin GPU (RECREAR_SIN_GPU=1), en esta misma máquina: la GPU tiene que dar lo mismo
ref = {}
for img in ("openmoji_castillo.png", "openmoji_cerebro.png", "openmoji_tortuga_contorno.png"):
    out = os.path.join(SAL, img + ".cpu.svg")
    q = subprocess.run([os.path.join(BIN, "recrear_pm_gpu" + EXE), os.path.join(AQUI, "imagenes", img), out], capture_output=True, text=True,
                       env={**ent, "RECREAR_SIN_GPU": "1"}, timeout=3600)
    if q.returncode or not os.path.exists(out): print("FALLO referencia en CPU", img, q.stderr[-300:]); fallos += 1; continue
    ref[img + ".svg"] = hashlib.sha256(open(out, "rb").read()).hexdigest()
filas = []
for trozo in ("", "512"):
    e = dict(ent)
    if trozo: e["RECREAR_GPU_TROZO_KB"] = trozo
    for svg, h in sorted(ref.items()):
        img = os.path.join(AQUI, "imagenes", svg[:-4]); out = os.path.join(SAL, svg[:-4] + (".t" + trozo if trozo else "") + ".gpu.svg")
        t = time.time()
        q = subprocess.run([os.path.join(BIN, "recrear_pm_gpu" + EXE), img, out], capture_output=True, text=True, env=e, timeout=3600)
        s = time.time() - t
        try: j = json.loads(q.stdout.strip().splitlines()[-1])
        except Exception: j = {}
        ok = q.returncode == 0 and os.path.exists(out) and hashlib.sha256(open(out, "rb").read()).hexdigest() == h and j.get("gpu") and j.get("quedan") == 0 and j.get("quedan_svg") == 0
        print(("OK   " if ok else "FALLO"), "recrear_pm_gpu", svg[:-4], f"trozo {trozo or 'normal'}", f"{s:.1f} s", j.get("gpu"), q.stderr[-300:], flush=True)
        filas.append({"imagen": svg[:-4], "trozo_kb": trozo or None, "igual": bool(ok), "segundos": round(s, 2), "gpu": j.get("gpu"), "ms_pm": j.get("ms_pm")})
        fallos += not ok
imgs = sorted(os.path.join(AQUI, "imagenes", f) for f in os.listdir(os.path.join(AQUI, "imagenes")))
q = subprocess.run([os.path.join(BIN, "comprobar_exacta" + EXE)] + imgs, capture_output=True, text=True, env=ent, timeout=3600)
print(q.stdout, q.stderr[-500:])
fallos += q.returncode != 0
json.dump({"gpu": info, "precision_maxima": filas, "exacta_robusta": q.stdout.splitlines(), "fallos": fallos}, open(os.path.join(SAL, "gpu.json"), "w"), ensure_ascii=False, indent=1)
print("Fallos:", fallos)
sys.exit(1 if fallos else 0)
