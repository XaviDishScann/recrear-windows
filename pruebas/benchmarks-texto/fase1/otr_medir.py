"""OTR: mide lo que deja prueba_edicion (borrar el texto superpuesto) frente a la imagen limpia (la de antes de poner el
texto, exacta píxel a píxel fuera de las letras).
Uso: python3 -I otr_medir.py MUESTRA_DIR RES_DIR [--salida X.json] [--hilos N]
     (con RECREAR_SONDA=…/sonda_tess y RECREAR_TESSDATA=… también cuenta las palabras que se siguen leyendo)

Por caso (la máscara del texto = los píxeles en que la entrada difiere de la limpia, con 2 px de margen):
  - psnr / ssim de la imagen entera frente a la limpia, y los de la entrada sin tocar (lo que hay que mejorar);
  - psnr_texto: el PSNR solo dentro de la máscara (lo borrado y reconstruido), y el de la entrada;
  - pEPs: píxeles con error de gris > 20 (en tanto por uno de la imagen) y pCEPs: los que además tienen sus 4 vecinos
    con error (las medidas clásicas de borrado de texto, SCUT-EnsText);
  - fuera: píxeles cambiados fuera de la máscara con 6 px de margen (tiene que ser 0);
  - palabras: de las palabras superpuestas de 3 letras o más que Tesseract lee en la entrada, las que sigue leyendo en
    el resultado (tiene que ser 0).
Reserva (OTR-easy y OTR-hard, los conjuntos de prueba del benchmark) y entrenamiento por separado."""
import json, os, subprocess, sys, tempfile
from multiprocessing import Pool
import numpy as np
from PIL import Image
from scipy import ndimage
from skimage.metrics import structural_similarity as ssim

SONDA, TESS = os.environ.get("RECREAR_SONDA"), os.environ.get("RECREAR_TESSDATA")

def psnr(a, b, m=None):
    d = (a - b) ** 2
    mse = float(d[m].mean()) if m is not None else float(d.mean())
    return 99.0 if mse == 0 else 10 * np.log10(255 ** 2 / mse)

def gris(a): return a[..., 0] * 0.299 + a[..., 1] * 0.587 + a[..., 2] * 0.114

def palabras_leidas(arr):
    if not SONDA or not TESS: return None
    with tempfile.NamedTemporaryFile(suffix=".png", delete=False) as f: p = f.name
    Image.fromarray(arr.astype(np.uint8)).save(p)
    try: o = subprocess.run([SONDA, p, TESS, "11"], capture_output=True, text=True, timeout=300, env={**os.environ, "OMP_THREAD_LIMIT": "1"}).stdout
    except Exception: o = ""
    os.unlink(p)
    return {"".join(c for c in w.lower() if c.isalnum()) for l in o.splitlines() if "|" in l for w in l.split("|", 1)[1].split()}

def medir(arg):
    x, mdir, rdir = arg
    i = x["image_id"]; rj, pa = os.path.join(rdir, f"{i}.json"), os.path.join(rdir, f"{i}_app.png")
    if not os.path.exists(rj): return None
    r = json.load(open(rj))
    c = dict(id=i, parte=x["parte"], conjunto=x["conjunto"])
    if "error" in r or not os.path.exists(pa): c.update(error=r.get("error", "sin imagen")); return c
    I = np.asarray(Image.open(os.path.join(mdir, x["archivo"])).convert("RGB")).astype(float)
    G = np.asarray(Image.open(os.path.join(mdir, x["objetivo_img"])).convert("RGB")).astype(float)
    P = np.asarray(Image.open(pa).convert("RGB")).astype(float)
    m0 = np.abs(I - G).max(2) > 0
    if not m0.any(): c.update(error="sin texto (la entrada es igual a la limpia)"); return c
    m = ndimage.binary_dilation(m0, iterations=2); m6 = ndimage.binary_dilation(m0, iterations=6)
    e = np.abs(gris(P) - gris(G)) > 20
    ce = e & np.roll(e, 1, 0) & np.roll(e, -1, 0) & np.roll(e, 1, 1) & np.roll(e, -1, 1)
    c.update(lineas=r.get("lineas"), borradas=len(r.get("tocadas", [])), cubierta=r.get("cubierta"), ms=r.get("ms"),
             psnr=psnr(P, G), psnr_entrada=psnr(I, G), psnr_texto=psnr(P, G, m), psnr_texto_entrada=psnr(I, G, m),
             ssim=float(ssim(P.astype(np.uint8), G.astype(np.uint8), channel_axis=2, data_range=255)),
             ssim_entrada=float(ssim(I.astype(np.uint8), G.astype(np.uint8), channel_axis=2, data_range=255)),
             peps=float(e.mean()), pceps=float(ce.mean()), fuera=int((np.abs(P - I).max(2)[~m6] > 0).sum()))
    obj = {"".join(ch for ch in w.lower() if ch.isalnum()) for w in x.get("palabras", [])}; obj = {w for w in obj if len(w) >= 3}
    li, lp = palabras_leidas(I), palabras_leidas(P)
    if li is not None:
        vistas = obj & li
        c.update(palabras_vistas=len(vistas), palabras_quedan=len(vistas & lp))
    return c

def resumen(C):
    C = [c for c in C if "error" not in c]
    n = len(C)
    if not n: return {}
    med = lambda k: round(float(np.mean([c[k] for c in C])), 4)
    mediana = lambda k: round(float(np.median([c[k] for c in C])), 4)
    out = {"casos": n, "con_algo_borrado_%": round(100 * sum(1 for c in C if c["borradas"]) / n, 2),
           "cubierta_media": med("cubierta") if all(c.get("cubierta") is not None for c in C) else None,
           "psnr": med("psnr"), "psnr_entrada": med("psnr_entrada"), "psnr_texto": med("psnr_texto"), "psnr_texto_entrada": med("psnr_texto_entrada"),
           "ssim": med("ssim"), "ssim_entrada": med("ssim_entrada"), "peps": med("peps"), "pceps": med("pceps"),
           "psnr_texto_mediana": mediana("psnr_texto"), "psnr_texto_entrada_mediana": mediana("psnr_texto_entrada"),
           "texto_mejor_que_entrada_%": round(100 * sum(1 for c in C if c["psnr_texto"] > c["psnr_texto_entrada"] + 0.5) / n, 2),
           "fuera_0px_%": round(100 * sum(1 for c in C if c["fuera"] == 0) / n, 2)}
    if all("palabras_vistas" in c for c in C):
        v = sum(c["palabras_vistas"] for c in C); q = sum(c["palabras_quedan"] for c in C)
        out["palabras_vistas_entrada"] = v; out["palabras_que_quedan_%"] = round(100 * q / v, 2) if v else None
    return out

if __name__ == "__main__":
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    sal = sys.argv[sys.argv.index("--salida") + 1] if "--salida" in sys.argv else None
    hilos = int(sys.argv[sys.argv.index("--hilos") + 1]) if "--hilos" in sys.argv else 4
    for v in (sal, str(hilos)):
        if v in args: args.remove(v)
    MDIR, RDIR = args[0], args[1]
    muestra = json.load(open(os.path.join(MDIR, "muestra.json")))
    with Pool(hilos) as p: casos = [c for c in p.map(medir, [(x, MDIR, RDIR) for x in muestra], chunksize=1) if c]
    out = {"holdout": resumen([c for c in casos if c["parte"] == "holdout"]), "train": resumen([c for c in casos if c["parte"] == "train"]),
           "OTR_easy": resumen([c for c in casos if c["conjunto"] == "OTR_easy"]), "OTR_hard": resumen([c for c in casos if c["conjunto"] == "OTR_hard"]),
           "errores": sum(1 for c in casos if "error" in c), "sin_texto": sum(1 for c in casos if c.get("error", "").startswith("sin texto"))}
    print(json.dumps(out, ensure_ascii=False, indent=1))
    if sal: json.dump({"resumen": out, "casos": casos}, open(sal, "w"), ensure_ascii=False, indent=1)
