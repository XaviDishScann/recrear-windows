"""OTR (cyberagent/OTR, CC BY 4.0; fotos de MS-COCO y Open Images: no se suben): saca de los parquet bajados la muestra
y escribe el muestra.json de prueba_edicion (borrar las líneas que caen sobre el texto superpuesto).
Uso: python3 -I otr_preparar.py DATA SALIDA [--n N]
  DATA: la carpeta data/ con OTR_easy-*.parquet, OTR_hard-*.parquet y train-*.parquet. De cada conjunto, los N casos
  con el CRC32 del id más bajo (siempre los mismos). OTR-easy y OTR-hard son los conjuntos de prueba del benchmark:
  van a reserva (holdout); los de train, a entrenamiento: solo se afina mirando entrenamiento.
  Las cajas de las palabras vienen como [x izquierda, y abajo, x derecha, y arriba]; aquí, [x0, y0, x1, y1]."""
import glob, io, json, os, sys, zlib
import numpy as np
import pyarrow.parquet as pq
from PIL import Image

args = [a for a in sys.argv[1:] if not a.startswith("--")]
n = int(sys.argv[sys.argv.index("--n") + 1]) if "--n" in sys.argv else 100
if "--n" in sys.argv: args.remove(str(n))
DATA, SAL = args[:2]
os.makedirs(os.path.join(SAL, "img"), exist_ok=True); os.makedirs(os.path.join(SAL, "gt"), exist_ok=True)
muestra = []
for conj, parte in (("OTR_easy", "holdout"), ("OTR_hard", "holdout"), ("train", "train")):
    filas = []
    for f in sorted(glob.glob(os.path.join(DATA, f"{conj}-*.parquet"))):
        t = pq.read_table(f, columns=["id", "words", "word_bboxes"]).to_pylist()
        filas += [(zlib.crc32(f"{conj}/{os.path.basename(f)}/{r['id']}".encode()), f, k, r) for k, r in enumerate(t)]
    for c, f, k, r in sorted(filas, key=lambda x: x[0])[:n]:
        d = pq.read_table(f).slice(k, 1).to_pylist()[0]
        iid = f"{conj}_{c:08x}"
        for campo, sub in (("image", "img"), ("gt_image", "gt")):
            im = Image.open(io.BytesIO(d[campo]["bytes"]))
            if im.mode == "RGBA" and np.asarray(im)[..., 3].min() == 255: im = im.convert("RGB")
            im.save(os.path.join(SAL, sub, f"{iid}.png"))
        cajas = [[min(b[0], b[2]), min(b[1], b[3]), max(b[0], b[2]), max(b[1], b[3])] for b in d["word_bboxes"]]
        muestra.append({"image_id": iid, "archivo": f"img/{iid}.png", "objetivo_img": f"gt/{iid}.png", "cajas": cajas,
                        "palabras": d["words"], "conjunto": conj, "clase": d["class"], "parte": parte})
json.dump(muestra, open(os.path.join(SAL, "muestra.json"), "w"), ensure_ascii=False, indent=0)
print(len(muestra), "casos:", {c: sum(m["conjunto"] == c for m in muestra) for c in ("OTR_easy", "OTR_hard", "train")})
