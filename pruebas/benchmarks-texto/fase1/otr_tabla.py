"""Tabla de OTR con las variantes medidas por otr_medir.py: otr_tabla.py sin.json parches.json todo.json"""
import json, sys
nombres = ["antes (Tesseract + parches)", "+ detector y hueco del detector", "+ relleno MI-GAN (lo de ahora)"]
filas = [("casos", "casos"), ("cubierta_media", "parte de las cajas del texto borrada"), ("psnr_texto_mediana", "PSNR en el texto, mediana (dB)"),
         ("psnr_texto", "PSNR en el texto, media (dB)"), ("psnr", "PSNR de la imagen, media (dB)"), ("ssim", "SSIM de la imagen"),
         ("peps", "pEPs (menos es mejor)"), ("texto_mejor_que_entrada_%", "casos con el texto mejor que la entrada (%)"),
         ("palabras_que_quedan_%", "palabras que Tesseract sigue leyendo (%)"), ("fuera_0px_%", "0 px cambiados fuera del texto (%)")]
datos = [json.load(open(f))["resumen"] for f in sys.argv[1:4]]
for parte in ("holdout", "train", "OTR_easy", "OTR_hard"):
    print(f"\n### {parte}\n")
    print("| medida | " + " | ".join(nombres[:len(datos)]) + " |")
    print("|---|" + "---|" * len(datos))
    ent = datos[0][parte]
    for k, t in filas:
        vals = [d[parte].get(k) for d in datos]
        if all(v is None for v in vals): continue
        fmt = lambda v: "—" if v is None else (f"{v:.3f}" if isinstance(v, float) and abs(v) < 2 else (f"{v:.2f}" if isinstance(v, float) else str(v)))
        print(f"| {t} | " + " | ".join(fmt(v) for v in vals) + " |")
    if "psnr_texto_entrada_mediana" in ent:
        print(f"| (entrada sin tocar: PSNR en el texto, mediana) | {ent['psnr_texto_entrada_mediana']:.2f} | | |")
