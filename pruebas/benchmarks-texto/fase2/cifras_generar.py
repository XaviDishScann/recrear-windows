"""Batería de cifras: planos, tablas y formularios cuyas líneas no tienen letras (coordenadas «00-9», fechas, horas,
importes, referencias) y, a veces, unas pocas con letras en la misma familia (un título, una leyenda). Mide lo que hace
la app con las líneas que no dicen de qué fuente son: la familia, el grosor, el cuerpo y el texto (que la raya de una
celda no se lea como «|» ni se coma una cifra). Formato de BOE-ES: se mide con boe_medir.py y cifras_medir.py.
Uso: python3 -I cifras_generar.py FUENTES SALIDA [--n 40] [--parte train|holdout]
  --parte selecciona los índices pares o impares sin renumerarlos. --n cuenta páginas antes de filtrar.
  FUENTES: el catálogo de la app (rec_texto/fuentes: <familia>/files/<familia>-latin-<peso>-<estilo>.woff2, OFL o
  Apache). Se dibuja con FreeType y HarfBuzz (Pillow con raqm, con el hinting de FreeType, como el texto pequeño de un
  PDF o de una captura en Windows), un dibujante distinto del de la app.
Cada página (semilla fija; pares, entrenamiento; impares, reserva) lleva una familia de documento habitual (las de
COMUNES en codigo/texto/src/doc.rs que trae el catálogo), un cuerpo de 11 a 26 px, papel y tinta de oficina, rejilla
con o sin bordes (a 1-5 px de las cifras) y una forma de cifra: coordenadas, fechas, horas, importes, referencias o
porcentajes. Dos pistas: «limpia» (PNG) y «digital» (JPEG de calidad 55 a 90 con grano)."""
import argparse, json, os, random
from PIL import Image, ImageDraw, ImageFont

cli = argparse.ArgumentParser(description=__doc__)
cli.add_argument("fuentes")
cli.add_argument("salida")
cli.add_argument("--n", type=int, default=40)
cli.add_argument("--parte", choices=("train", "holdout"))
args = cli.parse_args()
N, FUENTES, SAL = args.n, args.fuentes, args.salida
if N <= 0 or (N < 2 and args.parte == "holdout"):
    cli.error("La selección de páginas está vacía")
os.makedirs(os.path.join(SAL, "img"), exist_ok=True)

FAMILIAS = ["Arimo", "Tinos", "Cousine", "Carlito", "Caladea", "Roboto", "Open Sans", "Lato", "Noto Sans", "Source Sans 3", "Montserrat", "Inter"]
PAPEL = [(255, 255, 255), (250, 246, 235), (221, 223, 235), (238, 238, 238), (230, 238, 248), (244, 241, 228)]
TINTA = [(0, 0, 0), (4, 5, 10), (40, 40, 40), (60, 60, 60), (20, 30, 90), (110, 20, 20)]
BORDE = [(77, 77, 77), (0, 0, 0), (120, 120, 130), (60, 70, 110)]
TITULOS = ["Plano de distribución, planta {n}", "Cuadro de superficies y cotas", "Relación de pagos del ejercicio", "Registro de entradas",
           "Hoja de mediciones, capítulo {n}", "Inventario de parcelas del polígono {n}"]
LEYENDAS = ["Escala 1:{n}00, cotas en metros", "Importes en euros, impuestos incluidos", "Fuente: elaboración propia", "Fecha de revisión y firma del técnico"]

def archivo(fam, wt):
    d = os.path.join(FUENTES, fam.lower().replace(" ", "-"), "files")
    p = os.path.join(d, f"{fam.lower().replace(' ', '-')}-latin-{wt}-normal.woff2")
    return p if os.path.exists(p) else None

def cara(fam, wt, size):
    return ImageFont.truetype(archivo(fam, wt), size, layout_engine=ImageFont.Layout.RAQM)

def cifra(r, forma, i, j):
    if forma == "coord": return f"{i:02d}-{j + r.choice([1, 4])}" if r.random() < 0.5 else f"{i:02d}-{j:02d}"
    if forma == "fecha": return f"{r.randint(1, 28):02d}/{r.randint(1, 12):02d}/{r.randint(2019, 2027)}"
    if forma == "hora": return f"{r.randint(0, 23):02d}:{r.choice(['00', '15', '30', '45'])}"
    if forma == "importe":
        v = r.randint(1, 999999) / 100.0 * r.choice([1, 1, 10, 100])
        e, d = f"{v:.2f}".split("."); e = f"{int(e):,}".replace(",", ".")
        return f"{e},{d}" + (" €" if r.random() < 0.5 else "")
    if forma == "ref": return f"{r.randint(100, 999)}-{r.randint(1000, 9999)}"
    return f"{r.randint(0, 99)},{r.randint(0, 9)} %"

muestra = []
fams = [f for f in FAMILIAS if archivo(f, 400)]
if not fams: cli.error("No se encontró ninguna de las familias de la batería")
if args.parte:
    faltan = [f"{f} {w}" for f in FAMILIAS for w in (400, 700) if not archivo(f, w)]
    if faltan: cli.error(f"El catálogo no permite repetir la partición completa. Faltan {faltan}")
print("familias:", fams)
for k in range(N):
    parte = "train" if k % 2 == 0 else "holdout"
    if args.parte and parte != args.parte: continue
    r = random.Random(7000 + k)
    fam = fams[(k // 2) % len(fams)]
    wt = 700 if (r.random() < 0.2 and archivo(fam, 700)) else 400
    sz = r.randint(11, 26)
    forma = r.choice(["coord", "coord", "fecha", "hora", "importe", "ref", "pct"])
    papel = r.choice(PAPEL); tinta = r.choice(TINTA)
    con_bordes = r.random() < 0.65; grosor_b = r.choice([1, 2, 3]); col_b = r.choice(BORDE)
    con_letras = r.random() < 0.4
    f = cara(fam, wt, sz)
    muestras = [cifra(r, forma, i, j) for i in range(3) for j in range(3)]
    ancho_c = int(max(f.getlength(t) for t in muestras) + sz * r.uniform(1.2, 3.0))
    alto_c = int(sz * r.uniform(1.6, 3.2))
    cols, filas = r.randint(3, 6), r.randint(4, 7)
    M = 30; arriba = M + (int(sz * 3.2) if con_letras else 0)
    W, H = M * 2 + cols * ancho_c, arriba + filas * alto_c + M + (int(sz * 2.2) if con_letras else 0)
    img = Image.new("RGB", (W, H), papel); px = img.load()
    for y in range(H):
        for x in range(W):
            v = r.randint(-3, 3); p = px[x, y]; px[x, y] = tuple(max(0, min(255, c + v)) for c in p)
    d = ImageDraw.Draw(img)
    lineas = []
    def apunta(texto, x0, x1, base, asc, des, wt_, cuerpo):
        lineas.append({"texto": texto, "caja": [round(x0, 1), round(base - asc, 1), round(x1, 1), round(base + des, 1)], "fuente": fam,
                       "grosor": wt_, "cursiva": False, "cuerpo": float(cuerpo), "escala_h": 1.0})
    if con_letras:
        ft = cara(fam, 700 if archivo(fam, 700) else 400, int(sz * 1.4)); t = r.choice(TITULOS).format(n=r.randint(1, 9))
        base = M + int(sz * 1.5); d.text((M, base), t, font=ft, fill=tinta, anchor="ls"); a, de = ft.getmetrics()
        apunta(t, M, M + ft.getlength(t), base, a, de, 700 if archivo(fam, 700) else 400, int(sz * 1.4))
    alin = r.choice(["dcha_abajo", "centro", "izq_arriba"])
    for i in range(filas):
        for j in range(cols):
            x0, y0 = M + j * ancho_c, arriba + i * alto_c
            if con_bordes: d.rectangle([x0, y0, x0 + ancho_c, y0 + alto_c], outline=col_b, width=grosor_b)
            t = cifra(r, forma, i, j); a, de = f.getmetrics(); w = f.getlength(t)
            hueco = r.randint(1, 5) + (grosor_b if con_bordes else 0)
            if alin == "dcha_abajo": x, base = x0 + ancho_c - hueco - w, y0 + alto_c - hueco - de
            elif alin == "centro": x, base = x0 + (ancho_c - w) / 2, y0 + (alto_c + a - de) / 2
            else: x, base = x0 + hueco + 2, y0 + hueco + a
            d.text((x, base), t, font=f, fill=tinta, anchor="ls")
            apunta(t, x, x + w, base, a, de, wt, sz)
    if con_letras:
        fl = cara(fam, 400, max(11, int(sz * 0.9))); t = r.choice(LEYENDAS).format(n=r.randint(1, 5)); base = H - M
        d.text((M, base), t, font=fl, fill=tinta, anchor="ls"); a, de = fl.getmetrics()
        apunta(t, M, M + fl.getlength(t), base, a, de, 400, max(11, int(sz * 0.9)))
    iid = f"c_{k:03d}"
    base_ = os.path.join(SAL, "img", iid); img.save(base_ + ".png")
    comun = {"documento": iid, "pagina": 1, "fecha": "", "seccion": "cifras", "ppp": 96, "parte": parte, "lineas": lineas, "w": W, "h": H, "familia": fam,
             "forma": forma, "bordes": con_bordes, "letras": con_letras, "cuerpo": sz, "grosor": wt}
    muestra.append({"image_id": iid + "_limpia", "archivo": f"img/{iid}.png", "pista": "limpia", **comun})
    img.save(base_ + "_digital.jpg", quality=r.randint(55, 90))
    muestra.append({"image_id": iid + "_digital", "archivo": f"img/{iid}_digital.jpg", "pista": "digital", **comun})
with open(os.path.join(SAL, "muestra.json"), "w", encoding="utf-8") as f:
    json.dump(muestra, f, ensure_ascii=False)
print(len(muestra) // 2, "páginas ×2 pistas;", sum(len(m["lineas"]) for m in muestra) // 2, "líneas")
