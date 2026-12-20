"""TextEdit: mide lo que deja prueba_edicion (cambiar el texto `a` por `b`) con el protocolo de lectura del benchmark
(eval_pipeline/classic_metrics_eval.py de opencompass/TextEdit, portado tal cual) y dos medidas propias.
Uso: RECREAR_SONDA=…/sonda_tess RECREAR_TESSDATA=… python3 -I textedit_medir.py MUESTRA_DIR RES_DIR [--salida X.json] [--hilos N]

Protocolo del benchmark (por caso, con el mismo lector para todo): se lee el original y se busca la línea con el texto
viejo; se lee la imagen editada y, en la zona de esa línea, el parecido con el texto nuevo (precisión del objetivo,
×0,2 si sigue el viejo y no sale el nuevo); el resto de líneas, frente a las del original (precisión, exhaustividad y
F1, el objetivo pesa la mitad); y ROI-NED. El benchmark lee con PaddleOCR; aquí lee Tesseract (sonda_tess, psm 11:
texto suelto), así que las cifras no se comparan con su tabla: se compara la app con la imagen objetivo (la editada a
mano), leídas igual. Medidas propias:
  - fuera: píxeles cambiados respecto al original fuera de la zona tocada (las cajas de las líneas cambiadas, la vieja
    y la nueva, con medio alto de línea de margen): tiene que ser 0;
  - texto_ok: en el recorte de la zona tocada (psm 6) se leen las letras del texto nuevo.
Entrenamiento y reserva por separado (el campo parte de la muestra)."""
import json, os, subprocess, sys, tempfile, unicodedata
from multiprocessing import Pool
import numpy as np
from PIL import Image

SONDA, TESS = os.environ.get("RECREAR_SONDA"), os.environ.get("RECREAR_TESSDATA")


# --- lo del benchmark (classic_ocr_tools.py y classic_metrics_eval.py), igual que allí -------------------------------
def norm(t):
    if not t: return ""
    t = unicodedata.normalize("NFKC", t).lower()
    return "".join(c for c in t if c.isalnum())

def lev(a, b):
    if len(a) < len(b): a, b = b, a
    prev = list(range(len(b) + 1))
    for i, ca in enumerate(a):
        cur = [i + 1]
        for j, cb in enumerate(b): cur.append(min(prev[j + 1] + 1, cur[j] + 1, prev[j] + (ca != cb)))
        prev = cur
    return prev[-1]

def get_ld(a, b): return 1 - lev(a, b) / (max(len(a), len(b)) + 1e-5)

def bbox_iou(a, b):
    xi1, yi1, xi2, yi2 = max(a[0], b[0]), max(a[1], b[1]), min(a[2], b[2]), min(a[3], b[3])
    inter = max(0, xi2 - xi1) * max(0, yi2 - yi1)
    u = (a[2] - a[0]) * (a[3] - a[1]) + (b[2] - b[0]) * (b[3] - b[1]) - inter
    return inter / u if u > 0 else 0.0

def union_bboxes(bs): return (min(b[0] for b in bs), min(b[1] for b in bs), max(b[2] for b in bs), max(b[3] for b in bs)) if bs else (0, 0, 0, 0)

def group_into_lines(items, y_threshold=10.0):
    if not items: return []
    s = sorted(items, key=lambda it: (it["bbox"][1] + it["bbox"][3]) / 2)
    lines, cur = [], [s[0]]
    for it in s[1:]:
        if abs((it["bbox"][1] + it["bbox"][3]) / 2 - (cur[-1]["bbox"][1] + cur[-1]["bbox"][3]) / 2) < y_threshold: cur.append(it)
        else: lines.append(cur); cur = [it]
    lines.append(cur)
    for l in lines: l.sort(key=lambda it: it["bbox"][0])
    return lines

def roi_ned(raw_items, gen_items, source_text, target_text):
    sn = norm(source_text); best, sb = 0.0, None
    for it in raw_items:
        s = get_ld(sn, norm(it["text"]))
        if s > 0.6 and s > best: best, sb = s, it["bbox"]
    if sb is None: return 0.0
    roi = sorted([it for it in gen_items if bbox_iou(it["bbox"], sb) > 0.3], key=lambda x: x["bbox"][0])
    if not roi: return 0.0
    pn, tn = norm("".join(it["text"] for it in roi)), norm(target_text)
    ned = get_ld(tn, pn)
    if get_ld(sn, pn) > 0.9 and get_ld(sn, tn) < 0.5: ned *= 0.2
    return ned

def metricas_ocr(raw_items, gen_items, source_text, target_text, w_target=0.5, iou_threshold=0.5):
    cero = dict(target_accuracy=0.0, precision=0.0, recall=0.0, f1=0.0, roi_ned=0.0)
    sn, tn = norm(source_text), norm(target_text)
    if not raw_items: return cero
    raw_lines = group_into_lines(raw_items)
    bi, bs = -1, 0.0
    for i, li in enumerate(raw_lines):
        ln = norm("".join(it["text"] for it in li))
        s = 1.0 if sn in ln else get_ld(sn, ln)
        if s > bs: bs, bi = s, i
    if bi == -1 or bs < 0.5: return cero
    if not gen_items: return cero
    reg = union_bboxes([it["bbox"] for it in raw_lines[bi]])
    gr, gb = [], []
    for it in gen_items:
        c = ((it["bbox"][0] + it["bbox"][2]) / 2, (it["bbox"][1] + it["bbox"][3]) / 2)
        (gr if bbox_iou(it["bbox"], reg) > iou_threshold or (reg[0] <= c[0] <= reg[2] and reg[1] <= c[1] <= reg[3]) else gb).append(it)
    ta = 0.0
    if gr:
        for it in gr: ta = max(ta, get_ld(tn, norm(it["text"])))
        for li in group_into_lines(gr): ta = max(ta, get_ld(tn, norm("".join(it["text"] for it in li))))
    todo = norm("".join(it["text"] for it in gen_items))
    if sn in todo and tn not in todo: ta *= 0.2
    raw_bg = group_into_lines([it for i, li in enumerate(raw_lines) if i != bi for it in li])
    gen_bg = group_into_lines(gb)
    usadas, sims = set(), []
    for rl in raw_bg:
        rn = norm("".join(it["text"] for it in rl)); cb, bj = 0.0, -1
        for j, gl in enumerate(gen_bg):
            if j in usadas: continue
            s = get_ld(rn, norm("".join(it["text"] for it in gl)))
            if s > cb: cb, bj = s, j
        if bj != -1: usadas.add(bj)
        sims.append(cb)
    ngt, npr = len(raw_bg), len(gen_bg)
    wbg = (1.0 - w_target) / ngt if ngt > 0 else 0.0
    tp = ta * w_target + sum(sims) * wbg
    rec = tp / (w_target + ngt * wbg); pre = tp / (w_target + npr * wbg)
    f1 = 2 * pre * rec / (pre + rec) if pre + rec > 0 else 0.0
    return dict(target_accuracy=ta, precision=pre, recall=rec, f1=f1, roi_ned=roi_ned(raw_items, gen_items, source_text, target_text))


# --- lectura con sonda_tess ----------------------------------------------------------------------------------------
def leer(arr, psm):
    """Las líneas que lee Tesseract: [{text, bbox}] (bbox en píxeles de arr)."""
    with tempfile.NamedTemporaryFile(suffix=".png", delete=False) as f: p = f.name
    Image.fromarray(arr.astype(np.uint8)).save(p)
    try: o = subprocess.run([SONDA, p, TESS, str(psm)], capture_output=True, text=True, timeout=300, env={**os.environ, "OMP_THREAD_LIMIT": "1"}).stdout
    except Exception: o = ""
    os.unlink(p)
    items = []
    for l in o.splitlines():
        if "|" not in l or "(" not in l: continue
        cab, txt = l.split("|", 1)
        try: bb = tuple(float(v) for v in cab[cab.index("(") + 1:cab.index(")")].split(","))
        except Exception: continue
        if txt.strip(): items.append({"text": txt.strip(), "bbox": bb})
    return items

def psnr(a, b):
    mse = float(((a - b) ** 2).mean()); return 99.0 if mse == 0 else 10 * np.log10(255 ** 2 / mse)


def medir(arg):
    x, mdir, rdir = arg
    i = str(x["image_id"]); rj, pa = os.path.join(rdir, f"{i}.json"), os.path.join(rdir, f"{i}_app.png")
    if not os.path.exists(rj): return None
    r = json.load(open(rj))
    c = dict(id=i, parte=x["parte"], categoria=x.get("categoria"), a=x["a"], b=x["b"])
    if "error" in r or not os.path.exists(pa):
        c.update(error=r.get("error", "sin imagen"), hallada=False); return c
    A = np.asarray(Image.open(os.path.join(mdir, x["archivo"])).convert("RGB")).astype(float)
    G = np.asarray(Image.open(os.path.join(mdir, x["objetivo_img"])).convert("RGB").resize((A.shape[1], A.shape[0]), Image.LANCZOS)).astype(float)
    P = np.asarray(Image.open(pa).convert("RGB")).astype(float)
    H, W = A.shape[:2]
    z = np.zeros((H, W), bool)
    zona = r.get("zona")
    if zona:
        # la caja de la línea es la de sus letras medidas; las letras grandes con sombra o contorno salen de ella, y el
        # texto nuevo también: margen de medio alto de línea (al menos 4 px)
        x0, y0, x1, y1 = zona; m = max(4, int(0.5 * (y1 - y0)))
        z[max(0, int(y0) - m):min(H, int(np.ceil(y1)) + m + 1), max(0, int(x0) - m):min(W, int(np.ceil(x1)) + m + 1)] = True
    cambiado = np.abs(P - A).max(2) > 0
    c.update(hallada=bool(r.get("hallada")), lineas=r.get("lineas"), coste=r.get("coste"), fallos=r.get("fallos", 0),
             tocadas=[(t["antes"], t["despues"], t["como"]) for t in r.get("tocadas", [])],
             fuera=int((cambiado & ~z).sum()), cambiados=int(cambiado.sum()), ms=r.get("ms"))
    # el protocolo del benchmark, leyendo igual el original, la app, la objetivo
    raw = leer(A, 11)
    for nom, M in (("app", P), ("obj", G)):
        for k, v in metricas_ocr(raw, leer(M, 11), x["a"], x["b"]).items(): c[f"{k}_{nom}"] = v
    # la zona tocada: ¿se leen las letras del texto nuevo?
    if zona:
        x0, y0, x1, y1 = zona; mh = max(4, int(0.3 * (y1 - y0)))
        g = lambda M: M[max(0, int(y0) - mh):min(H, int(y1) + mh + 1), max(0, int(x0) - mh):min(W, int(x1) + mh + 1)]
        for nom, M in (("app", P), ("obj", G)):
            t = norm(" ".join(it["text"] for it in leer(g(M), 6)))
            c[f"texto_ok_{nom}"] = norm(x["b"]) in t
            c[f"psnr_zona_{nom}"] = psnr(g(M), g(G)) if nom == "app" else None
        c["psnr_zona_entrada"] = psnr(g(A), g(G))
    return c


def resumen(C):
    n = len(C)
    if not n: return {}
    med = lambda k: round(float(np.mean([c.get(k, 0.0) or 0.0 for c in C])), 4)
    pct = lambda f: round(100 * sum(1 for c in C if f(c)) / n, 2)
    out = {"casos": n, "hallada_%": pct(lambda c: c.get("hallada")), "fuera_0px_%": pct(lambda c: c.get("hallada") and c.get("fuera") == 0),
           "texto_ok_app_%": pct(lambda c: c.get("texto_ok_app")), "texto_ok_obj_%": pct(lambda c: c.get("texto_ok_obj")),
           "errores": sum(1 for c in C if "error" in c), "no_cupo": sum(1 for c in C if c.get("fallos"))}
    for k in ("target_accuracy", "f1", "roi_ned", "precision", "recall"):
        out[f"{k}_app"], out[f"{k}_obj"] = med(f"{k}_app"), med(f"{k}_obj")
    # frente a la objetivo leída igual (1 = tan legible como la editada a mano)
    out["ta_relativa"] = round(out["target_accuracy_app"] / out["target_accuracy_obj"], 4) if out["target_accuracy_obj"] else None
    return out


if __name__ == "__main__":
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    sal = sys.argv[sys.argv.index("--salida") + 1] if "--salida" in sys.argv else None
    hilos = int(sys.argv[sys.argv.index("--hilos") + 1]) if "--hilos" in sys.argv else 4
    for v in (sal, str(hilos)):
        if v in args: args.remove(v)
    if not SONDA or not TESS: sys.exit("Faltan RECREAR_SONDA y RECREAR_TESSDATA")
    MDIR, RDIR = args[0], args[1]
    muestra = json.load(open(os.path.join(MDIR, "muestra.json")))
    with Pool(hilos) as p: casos = [c for c in p.map(medir, [(x, MDIR, RDIR) for x in muestra], chunksize=1) if c]
    out = {p: resumen([c for c in casos if c["parte"] == p]) for p in ("train", "holdout")}
    out["por_categoria"] = {k: resumen([c for c in casos if c.get("categoria") == k]) for k in sorted({c.get("categoria") for c in casos})}
    print(json.dumps({k: out[k] for k in ("train", "holdout")}, ensure_ascii=False, indent=1))
    if sal: json.dump({"resumen": out, "casos": casos}, open(sal, "w"), ensure_ascii=False, indent=1)
