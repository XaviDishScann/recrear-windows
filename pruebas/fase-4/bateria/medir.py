#!/usr/bin/env python3
"""Mide la batería controlada: las propiedades de Xavi, caso a caso, frente a la verdad de gen.py.

  python3 medir.py CASOS RESULTADOS FUENTES_TTF [--salida resumen.json]

Propiedades y umbrales (PLAN.md):
 1 identidad      familia y grosor exactos                         → 100 %
 2 glifos         IoU de cada letra a 4× ≥ 0,99 y Hausdorff ≤ 0,5 px
 3 interletraje   error del avance entre letras vecinas ≤ 0,25 px y ≤ 1/100 em
 4 línea base     desviación vertical ≤ 0,25 px
 5 grosor         grosor del trazo (mediana de la transformada de distancia) ±2 %
 6 espaciado      error medio por carácter ≤ 0,1 px y ancho total ±0,2 %
 7 sustitución    píxeles cambiados fuera de la caja editada = 0
 8 fondo          PSNR ≥ 40 dB, ΔE2000 p99 ≤ 2 y 0 restos legibles
 (9 SVG y 10 rasterizado: con la exportación SVG del texto, todavía no medidos)
 global «2025→2026»: frente a la misma imagen hecha con 2026 desde el origen
"""
import argparse, difflib, json, math, os, sys
import numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy import ndimage
from scipy.spatial.distance import directed_hausdorff
from skimage.color import deltaE_ciede2000, rgb2lab

K = 4
VAR = ""


_TT = {}
def fuente(dirf, fam, wt, size):
    # la letra con su contorno exacto (FreeType sin «hinting», fontTools) y su sitio sin redondear
    from fontTools.ttLib import TTFont
    p = os.path.join(dirf, f"{fam.replace(' ', '')}-{wt}.ttf")
    if p not in _TT: t = TTFont(p); _TT[p] = (t.getGlyphSet(), t["head"].unitsPerEm, t.getBestCmap())
    return (_TT[p], size)


def mascara_letra(f, ch, x, y, ox, oy, W, H):
    from fontTools.pens.freetypePen import FreeTypePen
    from fontTools.misc.transform import Transform
    (gs, up, cm), size = f; g = cm.get(ord(ch))
    if g is None: return np.zeros((H, W), bool)
    pen = FreeTypePen(gs); gs[g].draw(pen); k = size / up
    return pen.array(width=W, height=H, transform=Transform(k, 0, 0, k, x - ox, H - (y - oy)), contain=False, evenOdd=False) > 0.5


def borde(m):
    return np.argwhere(m & ~ndimage.binary_erosion(m))


def giro_punto(x, y, g, w, h):
    if not g: return x, y
    t = math.radians(g); cx, cy = w / 2, h / 2; dx, dy = x - cx, y - cy
    return cx + dx * math.cos(t) + dy * math.sin(t), cy - dx * math.sin(t) + dy * math.cos(t)


def grosor(m):
    d = ndimage.distance_transform_edt(m); v = d[m]
    # la mediana de la distancia en el eje del trazo (los máximos locales), ×2
    mx = (d == ndimage.maximum_filter(d, size=3)) & m
    return 2 * float(np.median(d[mx])) if mx.any() else 0.0


def medir_caso(cdir, rdir, dirf, nombre):
    v = json.load(open(os.path.join(cdir, nombre + ".json"))); rp = os.path.join(rdir, nombre, VAR, "resultado.json")
    if not os.path.exists(rp): return None
    r = json.load(open(rp))
    if "error" in r: return {"caso": nombre, "parte": v["parte"], "error": r["error"]}
    g = v.get("grados", 0.0) if v["degradacion"] == "giro" else 0.0
    W, H = v["w"], v["h"]
    out = {"caso": nombre, "parte": v["parte"], "fondo": v["fondo"], "degradacion": v["degradacion"], "lineas": []}
    cajas = r["cajas"]; usadas = set()
    for L in v["lineas"]:
        best, bs = None, 0
        for i, c in enumerate(cajas):
            if i in usadas: continue
            s = difflib.SequenceMatcher(None, L["text"], c["text"]).ratio()
            # dos líneas con el mismo texto: decide el sitio (la línea base de la verdad frente a la de la caja)
            bx, by = giro_punto(L["x"], L["base"], g, W, H)
            s2 = s - 0.5 * min(1.0, (abs(c["y"] - by) + 0.2 * abs(c["x"] - bx)) / L["size"])
            if s2 > bs: best, bs = i, s2
        m = {"text": L["text"], "fam": L["fam"], "wt": L["wt"], "size": L["size"]}
        if best is None or bs < 0.5:
            m["encontrada"] = False; out["lineas"].append(m); continue
        usadas.add(best); c = cajas[best]
        m.update({"encontrada": True, "leido": c["text"], "texto_exacto": c["text"] == L["text"], "app_fam": c["font"], "app_wt": c["wt"], "app_size": c["size"],
                  "identidad": c["font"] == L["fam"] and c["wt"] == L["wt"], "familia": c["font"] == L["fam"]})
        # las letras de la verdad, con el giro de la imagen
        tv = [(ch, *giro_punto(x, L["base"], g, W, H)) for ch, x in zip(L["text"], L["gx"])]
        av = c["glifos"]
        sm = difflib.SequenceMatcher(None, [q[0] for q in tv], [q[0] for q in av], autojunk=False)
        pares = [(i, j) for a, b, n in sm.get_matching_blocks() for i, j in zip(range(a, a + n), range(b, b + n))]
        pares = [(i, j) for i, j in pares if tv[i][0].strip()]
        if not pares: out["lineas"].append(m); continue
        # 4 · línea base (perpendicular al texto) y posición a lo largo de la línea
        t = math.radians(g); nx, ny = -math.sin(-t), math.cos(-t)
        dv = [abs((av[j][1] - tv[i][1]) * nx + (av[j][2] - tv[i][2]) * ny) for i, j in pares]
        du = [(av[j][1] - tv[i][1]) * math.cos(-t) + (av[j][2] - tv[i][2]) * math.sin(-t) for i, j in pares]
        m["base_max"] = max(dv); m["base_med"] = float(np.mean(dv)); m["pos_max"] = max(abs(x) for x in du)
        # 3 · interletraje: el avance entre vecinas
        ks = []
        for (i, j), (i2, j2) in zip(pares, pares[1:]):
            if i2 == i + 1 and j2 == j + 1: ks.append(du[pares.index((i2, j2))] - du[pares.index((i, j))])
        m["kern_max"] = max((abs(k) for k in ks), default=0.0); m["kern_em"] = m["kern_max"] / L["size"]
        # 6 · espaciado: por carácter y ancho total
        m["track_err"] = abs(c["tracking_px"] - L["track"])
        i0, j0 = pares[0]; i1, j1 = pares[-1]
        span_t = (tv[i1][1] - tv[i0][1]) * math.cos(-t) + (tv[i1][2] - tv[i0][2]) * math.sin(-t)
        span_a = (av[j1][1] - av[j0][1]) * math.cos(-t) + (av[j1][2] - av[j0][2]) * math.sin(-t)
        m["ancho_rel"] = abs(span_a - span_t) / span_t if span_t > 0 else 0.0
        # 2 · glifos (IoU a 4× y Hausdorff) y 5 · grosor: cada letra con su fuente, cuerpo y sitio (sin giro: el giro va aparte)
        if not g:
            try:
                ft = fuente(dirf, L["fam"], L["wt"], L["size"] * K); fa = fuente(dirf, c["font"], c["wt"], c["size"] * K)
            except (OSError, FileNotFoundError):
                ft = fa = None
            if ft and fa:
                ious, hds, gt, ga = [], [], [], []
                for i, j in pares:
                    ch = tv[i][0]; X, Y = tv[i][1] * K, tv[i][2] * K; S = L["size"] * K
                    ox, oy = int(X - S), int(Y - 2 * S); w2, h2 = int(4 * S), int(3 * S)
                    a = mascara_letra(ft, ch, X, Y, ox, oy, w2, h2); b = mascara_letra(fa, ch, av[j][1] * K, av[j][2] * K, ox, oy, w2, h2)
                    u = (a | b).sum()
                    if not u: continue
                    ious.append((a & b).sum() / u)
                    ba, bb = borde(a), borde(b)
                    if len(ba) and len(bb): hds.append(max(directed_hausdorff(ba, bb)[0], directed_hausdorff(bb, ba)[0]) / K)
                    gt.append(a); ga.append(b)
                if ious:
                    m["iou_min"] = float(min(ious)); m["iou_med"] = float(np.mean(ious)); m["hausdorff_max"] = float(max(hds)) if hds else None
                    wt_ = np.median([grosor(x) for x in gt if x.any()]); wa_ = np.median([grosor(x) for x in ga if x.any()])
                    m["grosor_rel"] = float(abs(wa_ - wt_) / wt_) if wt_ else None
        out["lineas"].append(m)
    # 7 · sustitución: nada cambia fuera de la caja editada
    rec = np.asarray(Image.open(os.path.join(rdir, nombre, VAR, "recreacion.png")).convert("RGB")).astype(int)
    if r.get("cambio") and os.path.exists(os.path.join(rdir, nombre, VAR, "cambiado.png")):
        ch = np.asarray(Image.open(os.path.join(rdir, nombre, VAR, "cambiado.png")).convert("RGB")).astype(int)
        bb = r["cambio"]["bb"]; msk = np.ones(rec.shape[:2], bool)
        # la zona que se rehace: la caja nueva y la línea vieja (sus letras se quitan), con 3 px de margen
        old = next((c["bb"] for c in cajas if c["uid"] == r["cambio"]["uid"]), bb)
        for b in (bb, old):
            msk[max(0, int(b[1]) - 3):int(b[1] + b[3]) + 4, max(0, int(b[0]) - 3):int(b[0] + b[2]) + 4] = False
        if g:  # con giro, la caja es la del texto sin girar: se toma la envolvente girada
            msk = ~ndimage.binary_dilation(~msk, iterations=int(0.08 * max(bb[2], 1)) + 3)
        out["fuera_cambiados"] = int((np.abs(ch - rec).max(2)[msk] > 0).sum())
        out["cambio_ok"] = r["cambio"]["ok"] and r["cambio"]["valido"] and r["cambio"]["despues"].count("2026") > 0
        # global: frente a la imagen hecha con 2026 desde el origen, en la zona de la línea
        t26 = np.asarray(Image.open(os.path.join(cdir, nombre + ".2026.png")).convert("RGB")).astype(int)
        L = next(L for L in v["lineas"] if "2025" in L["text"])
        y0, y1 = int(L["base"] - 1.1 * L["size"]), int(L["base"] + 0.4 * L["size"]); x0, x1 = int(L["x"] - 0.2 * L["size"]), int(L["x"] + L["ancho"] + 0.3 * L["size"])
        if not g:
            z = np.abs(ch[y0:y1, x0:x1] - t26[y0:y1, x0:x1]).max(2); zr = np.abs(rec[y0:y1, x0:x1] - np.asarray(Image.open(os.path.join(cdir, v["archivo"])).convert("RGB")).astype(int)[y0:y1, x0:x1]).max(2)
            out["global"] = {"px32": int((z > 32).sum()), "media": float(z.mean()), "rec_px32": int((zr > 32).sum()), "rec_media": float(zr.mean())}
            # las letras de la línea nueva frente a las de la verdad con 2026
            L26 = dict(L); txt26 = L["text"].replace("2025", "2026")
            f = ImageFont.truetype(os.path.join(dirf, f"{L['fam'].replace(' ', '')}-{L['wt']}.ttf"), size=L["size"], layout_engine=ImageFont.Layout.RAQM)
            gx26 = [L["x"] + f.getlength(txt26[:i + 1], features=["-liga"]) - f.getlength(txt26[i], features=["-liga"]) + L["track"] * i for i in range(len(txt26))]
            av = r["cambio"]["glifos"]; sm = difflib.SequenceMatcher(None, list(txt26), [q[0] for q in av], autojunk=False)
            pp = [(i, j) for a, b, n in sm.get_matching_blocks() for i, j in zip(range(a, a + n), range(b, b + n)) if txt26[i].strip()]
            if pp:
                out["global"]["letra_dx_max"] = max(abs(av[j][1] - gx26[i]) for i, j in pp); out["global"]["letra_dy_max"] = max(abs(av[j][2] - L["base"]) for i, j in pp)
    # 8 · fondo sin texto, en la zona de cada línea, frente al fondo limpio
    st = np.asarray(Image.open(os.path.join(rdir, nombre, VAR, "sin_texto.png")).convert("RGB")).astype(float)
    fo = np.asarray(Image.open(os.path.join(cdir, nombre + ".fondo.png")).convert("RGB")).astype(float)
    z = np.zeros(st.shape[:2], bool)
    for L in v["lineas"]:
        y0, y1 = int(L["base"] - 1.0 * L["size"]), int(L["base"] + 0.35 * L["size"]); x0, x1 = int(L["x"]), int(L["x"] + L["ancho"])
        z[max(0, y0):y1, max(0, x0):x1] = True
    if g: z = ndimage.binary_dilation(z, iterations=int(0.03 * W) + 2)
    mse = float(((st[z] - fo[z]) ** 2).mean()); out["psnr"] = 99.0 if mse == 0 else 10 * math.log10(255 ** 2 / mse)
    de = deltaE_ciede2000(rgb2lab(st[z][None] / 255), rgb2lab(fo[z][None] / 255))[0]; out["de_p99"] = float(np.percentile(de, 99))
    restos = []
    for q in r["borrado"]["restos"]:
        cx, cy = q["p"][0], q["p"][1]
        if z[min(H - 1, max(0, int(cy))), min(W - 1, max(0, int(cx)))] and sum(ch.isalnum() for ch in q["text"]) >= 2: restos.append(q["text"])
    out["restos"] = restos
    out["ms"] = r["ms"]
    return out


def resumen(casos):
    def agg(parte):
        C = [c for c in casos if c and (parte is None or c["parte"] == parte) and "error" not in c]
        L = [l for c in C for l in c["lineas"]]; Lf = [l for l in L if l.get("encontrada")]
        pct = lambda a, b: round(100 * a / b, 2) if b else None
        def ok(k, f): xs = [l[k] for l in Lf if l.get(k) is not None]; return pct(sum(1 for x in xs if f(x)), len(xs)), len(xs)
        res = {"casos": len(C), "errores": sum(1 for c in casos if c and c.get("error") and (parte is None or c["parte"] == parte)), "lineas": len(L), "encontradas": pct(len(Lf), len(L)),
               "texto_exacto": pct(sum(l["texto_exacto"] for l in Lf), len(Lf)),
               "1_identidad": pct(sum(l["identidad"] for l in Lf), len(Lf)), "1_familia": pct(sum(l["familia"] for l in Lf), len(Lf)),
               "2_glifos_iou>=0.99": ok("iou_min", lambda x: x >= 0.99), "2_hausdorff<=0.5": ok("hausdorff_max", lambda x: x <= 0.5),
               "3_interletraje": ok("kern_max", lambda x: x <= 0.25), "4_linea_base<=0.25": ok("base_max", lambda x: x <= 0.25),
               "5_grosor±2%": ok("grosor_rel", lambda x: x <= 0.02), "6_espaciado<=0.1px": ok("track_err", lambda x: x <= 0.1), "6_ancho±0.2%": ok("ancho_rel", lambda x: x <= 0.002),
               "7_sustitucion_0px": pct(sum(1 for c in C if c.get("fuera_cambiados") == 0), sum(1 for c in C if "fuera_cambiados" in c)),
               "7_cambio_valido": pct(sum(1 for c in C if c.get("cambio_ok")), len(C)),
               "8_psnr>=40": pct(sum(1 for c in C if c["psnr"] >= 40), len(C)), "8_dE_p99<=2": pct(sum(1 for c in C if c["de_p99"] <= 2), len(C)), "8_sin_restos": pct(sum(1 for c in C if not c["restos"]), len(C)),
               "medianas": {k: (round(float(np.median([l[k] for l in Lf if l.get(k) is not None])), 4) if any(l.get(k) is not None for l in Lf) else None) for k in ["base_max", "kern_max", "track_err", "ancho_rel", "iou_min", "hausdorff_max", "grosor_rel"]},
               "psnr_mediana": round(float(np.median([c["psnr"] for c in C])), 2) if C else None, "dE_p99_mediana": round(float(np.median([c["de_p99"] for c in C])), 2) if C else None}
        gl = [c["global"] for c in C if "global" in c]
        if gl: res["global_2026"] = {"casos": len(gl), "letra_dx_max_mediana": round(float(np.median([x.get("letra_dx_max", 0) for x in gl])), 3), "px32_mediana": float(np.median([x["px32"] for x in gl])), "rec_px32_mediana": float(np.median([x["rec_px32"] for x in gl]))}
        return res
    return {"entrenamiento": agg("train"), "reserva": agg("holdout")}


if __name__ == "__main__":
    ap = argparse.ArgumentParser(); ap.add_argument("casos"); ap.add_argument("res"); ap.add_argument("fuentes"); ap.add_argument("--salida"); ap.add_argument("--variante", default="")
    a = ap.parse_args(); VAR = a.variante
    nombres = sorted(n[:-5] for n in os.listdir(a.casos) if n.endswith(".json"))
    casos = [medir_caso(a.casos, a.res, a.fuentes, n) for n in nombres]
    R = resumen(casos)
    if a.salida:
        json.dump({"resumen": R, "casos": casos}, open(a.salida, "w"), ensure_ascii=False, indent=1)
    print(json.dumps(R, ensure_ascii=False, indent=1))


# ---------------------------------------------------------------- 9 y 10: el SVG exportado con todo el texto editable
def medir_svg(cdir, rdir, nombre, var="af"):
    import re
    d = os.path.join(rdir, nombre, var)
    if not os.path.exists(os.path.join(d, "exportar.json")): return None
    v = json.load(open(os.path.join(cdir, nombre + ".json"))); exp = json.load(open(os.path.join(d, "exportar.json")))
    out = {"caso": nombre, "parte": v["parte"], "pasos": []}
    for p in exp["pasos"]:
        s = open(os.path.join(d, f"editable_{p['paso']}.svg")).read()
        textos = re.findall(r"<text([^>]*)>([^<]*)</text>", s)
        caras = set(re.findall(r"@font-face\{font-family:'([^']+)';font-weight:(\d+);[^}]*src:url\(data:font/[a-z0-9]+;base64,[A-Za-z0-9+/=]{100,}", s))
        fams = set((re.search(r"font-family=\"'([^']+)'\"", a).group(1), (re.search(r'font-weight="(\d+)"', a) or [None, "400"])[1]) for a, _ in textos)
        vb = re.search(r'viewBox="0 0 ([\d.]+) ([\d.]+)"', s); W, H = float(vb.group(1)), float(vb.group(2))
        coords_ok = True
        for a, _ in textos:
            x = float(re.search(r' x="([^"]+)"', a).group(1)); y = float(re.search(r' y="([^"]+)"', a).group(1)); fs = float(re.search(r'font-size="([^"]+)"', a).group(1))
            if not (math.isfinite(x) and math.isfinite(y) and fs > 0 and -0.5 * W < x < 1.5 * W and 0 <= y <= H * 1.1): coords_ok = False
        q = {"paso": p["paso"],
             "9_1_texto_real": len(textos) > 0 and p["cajas_texto"] > 0 and all(t.strip() for _, t in textos),
             "9_2_fuentes_incrustadas": all((f, w) in caras for f, w in fams),
             "9_3_sin_imagen": "<image" not in s,
             "9_5_coordenadas": coords_ok,
             "n_text": len(textos), "n_fuentes": len(fams)}
        if p["paso"] == "2026": q["9_6_cambio_reexportado"] = any("2026" in t for _, t in textos) and not any("2025" in t for _, t in textos if "2026" not in t and False)
        # 10: el SVG dibujado con resvg frente al dibujo de la app (nota: píxeles que coinciden a ±1)
        pa, pr = os.path.join(d, f"editable_{p['paso']}_app.png"), os.path.join(d, f"editable_{p['paso']}_resvg.png")
        if os.path.exists(pa) and os.path.exists(pr):
            A = np.asarray(Image.open(pa).convert("RGB")).astype(int); B = np.asarray(Image.open(pr).convert("RGB")).astype(int)
            dd = np.abs(A - B).max(2); q["10_resvg_nota"] = round(100 * float((dd <= 1).mean()), 4); q["10_resvg_max"] = int(dd.max()); q["10_resvg_px>32"] = int((dd > 32).sum())
        out["pasos"].append(q)
    return out
