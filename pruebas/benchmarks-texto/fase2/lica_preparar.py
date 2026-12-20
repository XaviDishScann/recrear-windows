"""LICA (fase 2): diseños gráficos reales (presentaciones, publicaciones de Instagram, carteles, tarjetas, menús…) con la
verdad de cada texto: familia, grosor, cursiva, cuerpo, interletraje, interlineado, color y caja.
Uso: python3 -I lica_preparar.py LICA SALIDA [--n 60]
  LICA: la carpeta bajada de huggingface (lica-world/LICA, revisión 3df3ccf5, CC BY 4.0): metadata.csv, images/,
  layouts/ (la composición, con cada texto y su estilo como en CSS).
  De cada plantilla, su primer diseño (las variantes de una plantilla se parecen demasiado); entrenamiento o reserva
  por plantilla (CRC32 par: entrenamiento), así ninguna plantilla cae en las dos partes. N plantillas de cada parte,
  las de CRC32 más bajo.
  La verdad de cada texto: el texto como se ve (con su textTransform: mayúsculas, minúsculas, capitalizado), su caja en
  píxeles (la imagen es el diseño a escala 1), familia, grosor, cursiva, cuerpo (fontSize), interletraje en píxeles,
  interlineado, color (#RRGGBB), alineación y giro (los textos girados se miden aparte).
Nada de esto se sube al repositorio: solo este script, el que mide y las cifras. Los datos son solo datos."""
import csv, json, math, os, re, sys, zlib

args = [a for a in sys.argv[1:] if not a.startswith("--")]
N = int(sys.argv[sys.argv.index("--n") + 1]) if "--n" in sys.argv else 60
if "--n" in sys.argv: args.remove(str(N))
LICA, SAL = args[:2]
os.makedirs(SAL, exist_ok=True)
if not os.path.exists(os.path.join(SAL, "images")): os.symlink(os.path.abspath(os.path.join(LICA, "images")), os.path.join(SAL, "images"))

def px(v, size=None):
    """«36px» → 36; «0.05em» → 0,05 × cuerpo; «normal» o nada → None."""
    if v is None: return None
    v = str(v).strip()
    try:
        if v.endswith("px"): return float(v[:-2])
        if v.endswith("em") and size: return float(v[:-2]) * size
        if v.endswith("%") and size: return float(v[:-1]) / 100 * size
        return float(v)
    except ValueError: return None

def color(v):
    m = re.match(r"rgba?\(\s*(\d+)[,\s]+(\d+)[,\s]+(\d+)", str(v or ""))
    if m: return "#%02X%02X%02X" % tuple(int(x) for x in m.groups())
    if str(v).startswith("#") and len(str(v)) == 7: return str(v).upper()
    return None

def giro(t):
    """El giro en grados de un transform de CSS (rotate(…) o matrix(a, b, …)); 0 si no hay; None si no se entiende."""
    if not t or t == "none": return 0.0
    m = re.search(r"rotate\(\s*(-?[\d.]+)deg", t)
    if m: return float(m.group(1))
    m = re.search(r"matrix\(\s*(-?[\d.e]+)[,\s]+(-?[\d.e]+)", t)
    if m: return math.degrees(math.atan2(float(m.group(2)), float(m.group(1))))
    return None

def visible(texto, tt):
    if tt == "uppercase": return texto.upper()
    if tt == "lowercase": return texto.lower()
    if tt == "capitalize": return " ".join(w[:1].upper() + w[1:] for w in texto.split(" "))
    return texto

def textos(L):
    out = []
    def walk(c, dx=0.0, dy=0.0):
        if isinstance(c, dict):
            if c.get("type") == "TEXT" and str(c.get("text", "")).strip():
                size = px(c.get("fontSize"))
                fam, _, wsuf = str(c.get("fontFamily", "")).partition("--")
                wt = int(float(c.get("fontWeight") or (wsuf if wsuf.isdigit() else 400) or 400))
                x0, y0 = (px(c.get("left")) or 0.0) + dx, (px(c.get("top")) or 0.0) + dy
                w, h = px(c.get("width")) or 0.0, px(c.get("height")) or 0.0
                out.append({"texto": visible(str(c["text"]), c.get("textTransform")), "caja": [round(x0, 2), round(y0, 2), round(x0 + w, 2), round(y0 + h, 2)],
                            "fuente": fam.strip(), "grosor": wt, "cursiva": str(c.get("fontStyle", "normal")) == "italic", "cuerpo": size,
                            "interletraje": round(px(c.get("letterSpacing"), size) or 0.0, 3), "interlineado": px(c.get("lineHeight"), size),
                            "color": color(c.get("color")), "alineacion": c.get("textAlign"), "giro": giro(c.get("transform"))})
                return
            # los grupos llevan sus hijos con posición relativa a ellos
            if c.get("type") == "GROUP":
                gx, gy = (px(c.get("left")) or 0.0) + dx, (px(c.get("top")) or 0.0) + dy
                for v in c.get("components", c.get("children", [])) or []: walk(v, gx, gy)
                return
            for k, v in c.items():
                if k in ("components", "children"): walk(v, dx, dy)
        elif isinstance(c, list):
            for v in c: walk(v, dx, dy)
    walk(L)
    return out

# solo imágenes (la categoría «Videos» trae un .mp4 por diseño)
filas = [r for r in csv.DictReader(open(os.path.join(LICA, "metadata.csv"))) if r["file_name"].lower().endswith((".png", ".jpg", ".jpeg", ".webp"))]
por_plantilla = {}
for r in filas: por_plantilla.setdefault(r["template_id"], []).append(r)
muestra = []
for parte, resto in (("train", 0), ("holdout", 1)):
    plantillas = sorted((t for t in por_plantilla if zlib.crc32(t.encode()) % 2 == resto), key=lambda t: zlib.crc32(t.encode()))
    n = 0
    for t in plantillas:
        r = min(por_plantilla[t], key=lambda r: int(r["template_layout_index"]))
        L = json.load(open(os.path.join(LICA, "layouts", t, r["layout_id"] + ".json")))
        ts = textos(L)
        if not ts: continue
        muestra.append({"image_id": r["layout_id"], "archivo": r["file_name"], "plantilla": t, "categoria": r["category"], "parte": parte,
                        "w": int(r["width"]), "h": int(r["height"]), "textos": ts})
        n += 1
        if n >= N: break
json.dump(muestra, open(os.path.join(SAL, "muestra.json"), "w"), ensure_ascii=False)
print(len(muestra), "diseños;", sum(len(m["textos"]) for m in muestra), "textos;", sum(1 for m in muestra if m["parte"] == "train"), "de entrenamiento")
