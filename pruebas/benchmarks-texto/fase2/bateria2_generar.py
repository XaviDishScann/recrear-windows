"""Batería sintética de la fase 2: páginas de documento en español con lo que enseñó el BOE, con la verdad exacta de cada
línea y en el formato de BOE-ES (se mide con boe_medir.py).
Uso: python3 -I bateria2_generar.py FUENTES SALIDA [--n 40]
  FUENTES: el catálogo de la app (rec_texto/fuentes: <familia>/files/<familia>-latin-<peso>-<estilo>.woff2, OFL o
  Apache). Se dibuja con FreeType y HarfBuzz (Pillow con raqm), un dibujante distinto del de la app.
Cada página (semilla fija; pares, entrenamiento; impares, reserva) lleva, en una familia de documento:
  - una cabecera con sus partes separadas por varios espacios («Núm. 213      Sec. III.   Pág. 4512»), en negrita y color;
  - un nombre de ministerio en mayúsculas estrechado a lo ancho (escala horizontal del 60 al 90 %);
  - una línea con dos estilos («Primera.» en redonda y el título en cursiva);
  - párrafos justificados (espacio de más entre palabras) con tildes, eñes, diéresis, ¿¡, «», ordinales (6.ª, n.º),
    el signo de multiplicar, euros y porcentajes;
  - una firma con raya corta («2026.–El Secretario…»).
Dos pistas, como BOE-ES: «limpia» y «digital» (desenfoque, ruido, JPEG, leve giro y luz desigual)."""
import io, json, math, os, random, sys, zlib
from PIL import Image, ImageDraw, ImageFilter, ImageFont

args = [a for a in sys.argv[1:] if not a.startswith("--")]
N = int(sys.argv[sys.argv.index("--n") + 1]) if "--n" in sys.argv else 40
if "--n" in sys.argv: args.remove(str(N))
FUENTES, SAL = args[:2]
os.makedirs(os.path.join(SAL, "img"), exist_ok=True)

FAMILIAS = ["Arimo", "Roboto", "Open Sans", "Lato", "Noto Sans", "Noto Serif", "PT Serif", "Merriweather", "Tinos", "Source Sans 3", "Carlito", "Libre Franklin", "IBM Plex Sans", "Work Sans"]
FRASES = [
    "En cumplimiento de lo dispuesto en el artículo 48.8 de la Ley 40/2015, de 1 de octubre, se publica el convenio",
    "suscrito entre ambas partes para la mejora de la atención a la ciudadanía en materia de justicia digital.",
    "La Dirección General resolverá en el plazo máximo de tres meses; transcurrido dicho plazo sin resolución expresa,",
    "se entenderá desestimada la solicitud, sin perjuicio de la obligación de resolver que establece la normativa.",
    "¿Qué documentación debe acompañarse? La señalada en el anexo II, con la firma electrónica de la persona interesada.",
    "¡Atención! Las solicitudes presentadas fuera de plazo no serán admitidas a trámite en ningún caso.",
    "El importe total asciende a 7.400 € (siete mil cuatrocientos euros), con un incremento del 3,5 % respecto al año anterior.",
    "Óleo sobre lienzo de 105 × 86 cm, firmado y fechado en el ángulo inferior derecho; lote n.º 794 de la subasta.",
    "De conformidad con el artículo 148.1.6.ª de la Constitución, la Comunidad Autónoma asume la competencia exclusiva.",
    "Los pingüinos del zoológico de Ñuñoa recibirán la visita de los alumnos de 5.º curso el próximo miércoles.",
    "La comisión mixta, reunida en Cádiz y en Logroño, aprobó por unanimidad el acuerdo de transferencia de servicios.",
    "Se acompaña fotocopia o escaneo de la escritura de ampliación y distribución de la hipoteca, de fecha 12 de junio.",
    "El Real Decreto 1956/1983, de 29 de junio, regula el funcionamiento de las comisiones mixtas de transferencias.",
    "Las partes intervienen en nombre y representación de sus respectivas instituciones, con capacidad legal suficiente.",
    "Contra la presente resolución, que pone fin a la vía administrativa, cabe interponer recurso de reposición.",
    "El órgano instructor examinará las alegaciones y, en su caso, propondrá la concesión o denegación de la ayuda.",
    "Medidas de la pieza: 4 × 18 × 18 cm. Procedencia: colección particular; adquirida en 1983 por don José Núñez.",
    "La duración del contrato será de veinticuatro meses, prorrogable por períodos anuales hasta un máximo de cinco años.",
    "El 0,7 % de la cuota íntegra se destinará a fines de interés social, según la elección de cada contribuyente.",
    "«Boletín Oficial del Estado», número 264, de 3 de noviembre: corrección de errores de la Orden de 14 de octubre.",
]
MINISTERIOS = ["MINISTERIO DE HACIENDA Y FUNCIÓN PÚBLICA", "MINISTERIO DE CULTURA", "MINISTERIO DE ECONOMÍA, COMERCIO Y EMPRESA",
               "MINISTERIO DE POLÍTICA TERRITORIAL", "MINISTERIO DE EDUCACIÓN, FORMACIÓN PROFESIONAL Y DEPORTES", "MINISTERIO DE SANIDAD"]
ETIQUETAS = [("Primera.", "Objeto del convenio."), ("Segunda.", "Compromisos de las partes."), ("Artículo 3.", "Ámbito de aplicación."),
             ("Cuarta.", "Vigencia y duración."), ("Quinta.", "Comisión de seguimiento."), ("Artículo 7.", "Régimen jurídico.")]
ROMANOS = ["I", "II", "III", "IV", "V"]

def archivo(fam, wt, it):
    d = os.path.join(FUENTES, fam.lower().replace(" ", "-"), "files")
    p = os.path.join(d, f"{fam.lower().replace(' ', '-')}-latin-{wt}-{'italic' if it else 'normal'}.woff2")
    return p if os.path.exists(p) else None

def cara(fam, wt, it, size):
    p = archivo(fam, wt, it)
    return ImageFont.truetype(p, size, layout_engine=ImageFont.Layout.RAQM) if p else None

def dibuja_tramos(img, x, y, tramos, color, ws=0.0):
    """Dibuja los tramos (texto, cara) seguidos desde (x, línea base y), con ws píxeles de más tras cada espacio entre
    palabras; devuelve x final, ascendente y descendente máximos."""
    d = ImageDraw.Draw(img); asc = des = 0
    for t, f in tramos:
        a, b = f.getmetrics(); asc, des = max(asc, a), max(des, b)
        palabras = t.split(" ")
        for k, p in enumerate(palabras):
            if p: d.text((x, y), p, font=f, fill=color, anchor="ls")
            x += f.getlength(p)
            if k < len(palabras) - 1: x += f.getlength(" ") + ws
    return x, asc, des

def degradar(im, semilla):
    r = random.Random(semilla); w, h = im.size
    luz = Image.linear_gradient("L").resize((w, h)).rotate(r.uniform(0, 360), expand=False)
    im = Image.composite(im, Image.blend(im, Image.new("RGB", (w, h), (r.randint(150, 200),) * 3), 0.35), luz.point(lambda v: 255 - int(v * r.uniform(0.2, 0.5))))
    f = r.uniform(0.55, 0.8); im = im.resize((int(w * f), int(h * f)), Image.BILINEAR).resize((w, h), Image.BILINEAR)
    im = im.filter(ImageFilter.GaussianBlur(r.uniform(0.4, 1.1))).rotate(r.uniform(-1.2, 1.2), resample=Image.BICUBIC, fillcolor=(245, 245, 240))
    ruido = Image.effect_noise((w, h), r.uniform(2, 6)).convert("RGB")
    im = Image.blend(im, ruido, 0.04)
    b = io.BytesIO(); im.save(b, "JPEG", quality=r.randint(55, 85)); b.seek(0)
    return Image.open(b).convert("RGB")

muestra = []
fams = [f for f in FAMILIAS if all(archivo(f, w, i) for w in (400, 700) for i in (False, True))]
print("familias con redonda, cursiva y negrita:", fams)
for k in range(N):
    r = random.Random(1000 + k)
    fam = fams[k % len(fams)]
    sz = r.choice([24, 26, 28, 30]); W, M = 1400, 90
    img = Image.new("RGB", (W, 1700), (255, 255, 255))
    lineas = []; y = M + sz
    def apunta(texto, x0, x1, base, asc, des, wt, it, cuerpo, esc=1.0, fam_=None):
        lineas.append({"texto": texto, "caja": [round(x0, 1), round(base - asc, 1), round(x1, 1), round(base + des, 1)], "fuente": fam_ or fam,
                       "grosor": wt, "cursiva": it, "cuerpo": float(cuerpo), "escala_h": round(esc, 3)})
    # cabecera: tres partes separadas por varios espacios, en negrita y azul oscuro
    fb = cara(fam, 700, False, sz)
    cab = f"Núm. {r.randint(100, 320)}{' ' * r.randint(4, 7)}Sec. {r.choice(ROMANOS)}.{' ' * r.randint(2, 4)}Pág. {r.randint(1000, 99999)}"
    x1, a, d = dibuja_tramos(img, M, y, [(cab, fb)], (0, 68, 122)); apunta(cab, M, x1, y, a, d, 700, False, sz)
    y += int(2.2 * sz)
    # ministerio en mayúsculas, estrechado (dibujado aparte y escalado a lo ancho)
    esc = round(r.uniform(0.6, 0.9), 3); szm = int(sz * 1.8); txt = r.choice(MINISTERIOS)
    # que quepa en la caja, ya estrechado
    while szm > sz and cara(fam, 400, False, szm).getlength(txt) * esc > W - 2 * M: szm -= 2
    fm = cara(fam, 400, False, szm); wl = fm.getlength(txt); a, d = fm.getmetrics()
    tmp = Image.new("RGB", (int(wl) + 4, a + d + 4), (255, 255, 255)); ImageDraw.Draw(tmp).text((2, a + 2), txt, font=fm, fill=(0, 0, 0), anchor="ls")
    tmp = tmp.resize((max(1, int(round(tmp.width * esc))), tmp.height), Image.LANCZOS)
    xm = (W - tmp.width) // 2; img.paste(tmp, (xm, y - a - 2)); apunta(txt, xm + 2 * esc, xm + 2 * esc + wl * esc, y, a, d, 400, False, szm, esc)
    y += int(1.9 * sz)
    # dos estilos en una línea: la etiqueta en redonda y el título en cursiva, separados por un espacio largo
    et, ti = r.choice(ETIQUETAS); fr, fi = cara(fam, 400, False, sz), cara(fam, 400, True, sz)
    xa, a, d = dibuja_tramos(img, M, y, [(et, fr)], (0, 0, 0)); xb, a2, d2 = dibuja_tramos(img, xa + sz, y, [(ti, fi)], (0, 0, 0))
    n_r, n_i = sum(c.isalpha() for c in et), sum(c.isalpha() for c in ti)
    apunta(f"{et} {ti}", M, xb, y, max(a, a2), max(d, d2), 400, n_i > n_r, sz)
    y += int(1.8 * sz)
    # párrafos justificados al ancho de la caja, menos la última línea del párrafo
    ancho = W - 2 * M
    frases = r.sample(FRASES, 6)
    for i, fr_ in enumerate(frases):
        if fr.getlength(fr_) > ancho:   # frase más larga que la caja: se recorta por palabras
            ps = fr_.split(" ")
            while ps and fr.getlength(" ".join(ps)) > ancho: ps.pop()
            fr_ = " ".join(ps)
        ws = 0.0; natural = fr.getlength(fr_); nesp = fr_.count(" ")
        if i % 3 != 2 and nesp > 0: ws = (ancho - natural) / nesp
        x1, a, d = dibuja_tramos(img, M, y, [(fr_, fr)], (0, 0, 0), ws); apunta(fr_, M, x1, y, a, d, 400, False, sz)
        y += int(1.2 * sz)
    # firma con raya corta
    y += int(0.6 * sz)
    firma = f"Madrid, {r.randint(1, 28)} de {r.choice(['octubre', 'noviembre', 'diciembre'])} de 2026.–{r.choice(['El Secretario de Estado de Justicia', 'La Directora General de Patrimonio Cultural', 'El Ministro de Cultura'])}"
    x1, a, d = dibuja_tramos(img, M + 40, y, [(firma, fr)], (0, 0, 0)); apunta(firma, M + 40, x1, y, a, d, 400, False, sz)
    y += int(2.0 * sz)
    img = img.crop((0, 0, W, min(img.height, y + M)))
    iid = f"b2_{k:03d}"; parte = "train" if k % 2 == 0 else "holdout"
    base = os.path.join(SAL, "img", iid); img.save(base + ".png")
    comun = {"documento": iid, "pagina": 1, "fecha": "", "seccion": "sintetica", "ppp": 200, "parte": parte, "lineas": lineas, "w": img.width, "h": img.height, "familia": fam}
    muestra.append({"image_id": iid + "_limpia", "archivo": f"img/{iid}.png", "pista": "limpia", **comun})
    degradar(img, zlib.crc32(iid.encode())).save(base + "_digital.jpg", quality=95)
    muestra.append({"image_id": iid + "_digital", "archivo": f"img/{iid}_digital.jpg", "pista": "digital", **comun})
json.dump(muestra, open(os.path.join(SAL, "muestra.json"), "w"), ensure_ascii=False)
print(len(muestra) // 2, "páginas ×2 pistas;", sum(len(m["lineas"]) for m in muestra) // 2, "líneas")
