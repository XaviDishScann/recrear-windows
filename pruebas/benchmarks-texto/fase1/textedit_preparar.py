"""TextEdit (opencompass/TextEdit, MIT; las imágenes son de terceros y no se suben): elige la muestra y escribe el
muestra.json de prueba_edicion (cambiar el texto `a` por `b`).
Uso: python3 -I textedit_preparar.py META DATOS SALIDA [--por-categoria N]
  META: carpeta con metadata.jsonl; DATOS: la carpeta data/ bajada; SALIDA: donde va muestra.json (con un enlace
  «datos» a DATOS). La muestra: de cada una de las 18 categorías, los N casos con el CRC32 del id más bajo (siempre los
  mismos). Entrenamiento o reserva por el CRC32 del id (par: entrenamiento; impar: reserva): solo se afina mirando
  entrenamiento."""
import json, os, sys, zlib

args = [a for a in sys.argv[1:] if not a.startswith("--")]
n_cat = int(sys.argv[sys.argv.index("--por-categoria") + 1]) if "--por-categoria" in sys.argv else 12
if "--por-categoria" in sys.argv: args.remove(str(n_cat))
META, DATOS, SAL = args[:3]
os.makedirs(SAL, exist_ok=True)
enlace = os.path.join(SAL, "datos")
if not os.path.islink(enlace): os.symlink(os.path.abspath(DATOS), enlace)
crc = lambda i: zlib.crc32(str(i).encode())
por = {}
for l in open(os.path.join(META, "metadata.jsonl"), encoding="utf-8"):
    r = json.loads(l)
    por.setdefault(r["category"], []).append(r)
muestra = []
for cat in sorted(por):
    for r in sorted(por[cat], key=lambda r: crc(r["id"]))[:n_cat]:
        rel = lambda u: "datos/" + u.split("/resolve/main/data/", 1)[1]
        muestra.append({"image_id": str(r["id"]), "archivo": rel(r["original_image"]), "objetivo_img": rel(r["gt_image"]),
                        "a": r["source_text"], "b": r["target_text"], "categoria": cat,
                        "parte": "train" if crc(r["id"]) % 2 == 0 else "holdout"})
json.dump(muestra, open(os.path.join(SAL, "muestra.json"), "w"), ensure_ascii=False, indent=0)
print(len(muestra), "casos:", sum(m["parte"] == "train" for m in muestra), "entrenamiento,", sum(m["parte"] == "holdout" for m in muestra), "reserva")
