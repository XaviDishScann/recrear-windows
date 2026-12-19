# VDE Bench (ediciones de texto en inglés): la página que deja la app nativa (prueba_vde) frente a la página objetivo.
# Uso: python3 vde_medir.py IMGDIR RESDIR [--salida X.json]
# Por caso, con la región editada (las cajas de label_output, con 3 px de margen):
#  - fuera: píxeles cambiados fuera de la región respecto a la entrada (tiene que ser 0);
#  - región: PSNR y SSIM frente al objetivo; también los de la entrada sin editar, como referencia;
#  - lectura: el texto que lee Tesseract en la región de nuestra página frente al del objetivo (parecido 0..1), y si
#    sale el texto nuevo (cambio) o ya no sale el viejo (borrado).
# Entrenamiento y reserva por separado (CRC32 del id).
import json, sys, os, subprocess, tempfile, unicodedata
import numpy as np
from PIL import Image
from skimage.metrics import structural_similarity as ssim

SONDA = "/tmp/work/target_app/release/sonda_tess"; TESS = "/tmp/work/ocrx"
def norm(s): return " ".join(unicodedata.normalize("NFKD", s).encode("ascii", "ignore").decode().lower().split())
def lev(a, b):
    if len(a) < len(b): a, b = b, a
    prev = list(range(len(b) + 1))
    for i, ca in enumerate(a):
        cur = [i + 1]
        for j, cb in enumerate(b): cur.append(min(prev[j + 1] + 1, cur[j] + 1, prev[j] + (ca != cb)))
        prev = cur
    return prev[-1]
def sim(a, b): return 1 - lev(a, b) / max(len(a), len(b), 1)
def leer(arr):
    with tempfile.NamedTemporaryFile(suffix=".png", delete=False) as f: p = f.name
    Image.fromarray(arr.astype(np.uint8)).save(p)
    try: o = subprocess.run([SONDA, p, TESS, "6"], capture_output=True, text=True, timeout=120).stdout
    except Exception: o = ""
    os.unlink(p)
    return " ".join(l.split("|", 1)[1].strip() for l in o.splitlines() if "|" in l)
def psnr(a, b):
    mse = float(((a - b) ** 2).mean()); return 99.0 if mse == 0 else 10 * np.log10(255 ** 2 / mse)

args = [a for a in sys.argv[1:] if not a.startswith("--")]
sal = sys.argv[sys.argv.index("--salida") + 1] if "--salida" in sys.argv else None
if sal in args: args.remove(sal)
IMG, RES = args[0], args[1]
casos = []
for x in json.load(open(os.path.join(IMG, "muestra.json"))):
    i = str(x["image_id"]); rj = os.path.join(RES, f"{i}.json"); pa = os.path.join(RES, f"{i}_app.png")
    if not os.path.exists(rj) or not os.path.exists(pa): continue
    r = json.load(open(rj))
    A = np.asarray(Image.open(os.path.join(IMG, x["archivo"])).convert("RGB")).astype(float)
    T = np.asarray(Image.open(os.path.join(IMG, x["objetivo_img"])).convert("RGB").resize((A.shape[1], A.shape[0]))).astype(float)
    P = np.asarray(Image.open(pa).convert("RGB")).astype(float)
    H, W = A.shape[:2]; z = np.zeros((H, W), bool)
    for b in x["rects"]: z[max(0, int(b[1]) - 3):min(H, int(b[3]) + 4), max(0, int(b[0]) - 3):min(W, int(b[2]) + 4)] = True
    if not z.any(): continue
    ys, xs = np.nonzero(z); y0, y1, x0, x1 = ys.min(), ys.max() + 1, xs.min(), xs.max() + 1
    fuera = int((np.abs(P - A).max(2)[~z] > 0).sum())
    g = lambda M: M[y0:y1, x0:x1]
    c = dict(id=i, parte=x["parte"], tipo=x["tipo"], hallada=r.get("hallada"), fuera=fuera,
             psnr_region=psnr(g(P), g(T)), psnr_region_entrada=psnr(g(A), g(T)),
             ssim_region=float(ssim(g(P).astype(np.uint8), g(T).astype(np.uint8), channel_axis=2, data_range=255)) if min(y1 - y0, x1 - x0) >= 7 else None,
             psnr_pagina=psnr(P, T))
    tp, tt = norm(leer(g(P))), norm(leer(g(T)))
    c["lectura_parecido"] = sim(tp, tt)
    c["texto_ok"] = (norm(x["b"]) in tp) if x["tipo"] == "text replace" else (norm(x["a"]) not in tp)
    c["obj_ok"] = (norm(x["b"]) in tt) if x["tipo"] == "text replace" else (norm(x["a"]) not in tt)
    c["leido_app"] = tp; c["leido_obj"] = tt; c["a"] = x["a"]; c["b"] = x["b"]; c["font"] = r.get("font"); c["parcial"] = r.get("parcial")
    casos.append(c)

def res(C):
    n = len(C)
    if not n: return {}
    m = lambda k: round(float(np.median([c[k] for c in C if c[k] is not None])), 3)
    return {"casos": n, "caja_hallada": round(100 * sum(1 for c in C if c["hallada"] is not None) / n, 2),
            "fuera_0px": round(100 * sum(1 for c in C if c["fuera"] == 0) / n, 2),
            "psnr_region_mediana": m("psnr_region"), "psnr_region_entrada_mediana": m("psnr_region_entrada"), "ssim_region_mediana": m("ssim_region"),
            "psnr_pagina_mediana": m("psnr_pagina"), "lectura_parecido_mediana": m("lectura_parecido"),
            "texto_ok": round(100 * sum(1 for c in C if c["texto_ok"]) / n, 2)}
out = {p: {"todo": res([c for c in casos if c["parte"] == p]), "cambio": res([c for c in casos if c["parte"] == p and c["tipo"] == "text replace"]),
           "borrado": res([c for c in casos if c["parte"] == p and c["tipo"] == "text deletion"])} for p in ("train", "holdout")}
print(json.dumps(out, ensure_ascii=False, indent=1))
if sal: json.dump({"resumen": out, "casos": casos}, open(sal, "w"), ensure_ascii=False, indent=1)
