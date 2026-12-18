#!/usr/bin/env python3
"""Redibuja la escena con Cairo: las mismas formas, medidas y colores que escena.json y recreacion.svg.

Uso:  python3 recrear_cairo.py [escala]
Crea recreacion.png (1 = tamaño del Original), recreacion.pdf y recreacion.svg.
Necesita pycairo:  pip install pycairo
Coordenadas en px del Original, origen arriba a la izquierda, ángulos en grados en sentido horario.
"""
import json, math, sys
import cairo

SCENE = json.loads(r'''{{ESCENA}}''')

def rgb(h):
    return tuple(int(h[i:i + 2], 16) / 255 for i in (1, 3, 5))

def shape(ctx, e):
    p = e.get("params", {})
    t = e["type"]
    if t == "circle":
        ctx.new_sub_path(); ctx.arc(p["cx"], p["cy"], p["r"], 0, 2 * math.pi)
    elif t == "ring":
        ctx.new_sub_path(); ctx.arc(p["cx"], p["cy"], p["r_out"], 0, 2 * math.pi)
        ctx.new_sub_path(); ctx.arc(p["cx"], p["cy"], p["r_in"], 0, 2 * math.pi)
    elif t == "ellipse":
        ctx.save(); ctx.translate(p["cx"], p["cy"]); ctx.rotate(math.radians(p["rot"])); ctx.scale(p["rx"], p["ry"])
        ctx.new_sub_path(); ctx.arc(0, 0, 1, 0, 2 * math.pi); ctx.restore()
    elif t == "rect":
        a = math.radians(p["rot"]); c, s = math.cos(a), math.sin(a); hw, hh = p["w"] / 2, p["h"] / 2
        for i, (u, v) in enumerate(((-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh))):
            (ctx.line_to if i else ctx.move_to)(p["cx"] + u * c - v * s, p["cy"] + u * s + v * c)
        ctx.close_path()
    elif t == "arc":
        ctx.new_sub_path(); ctx.arc(p["cx"], p["cy"], p["r_out"], math.radians(p["a0"]), math.radians(p["a1"]))
        ctx.arc_negative(p["cx"], p["cy"], p["r_in"], math.radians(p["a1"]), math.radians(p["a0"])); ctx.close_path()
    elif t == "vpath":
        for sp in e["paths"]:
            n = sp["nodes"]; k = len(n) // 6
            if k < 1:
                continue
            ctx.move_to(n[0], n[1])
            segs = [(i - 1, i) for i in range(1, k)] + ([(k - 1, 0)] if sp["closed"] and k > 1 else [])
            for a, b in segs:
                A, B = n[6 * a:6 * a + 6], n[6 * b:6 * b + 6]
                ctx.curve_to(A[4], A[5], B[2], B[3], B[0], B[1])
            if sp["closed"]:
                ctx.close_path()
    elif t == "stroke":
        L = e["line"]; ctx.move_to(L[0], L[1])
        for i in range(2, len(L), 2):
            ctx.line_to(L[i], L[i + 1])
    else:
        for L in e["loops"]:
            ctx.move_to(L[0], L[1])
            for i in range(2, len(L), 2):
                ctx.line_to(L[i], L[i + 1])
            ctx.close_path()

def draw(ctx):
    w = SCENE["window"]
    # lo mismo que hace el navegador: suavizado de borde por cobertura, relleno par-impar, sin trazo
    ctx.set_antialias(cairo.ANTIALIAS_GRAY)
    ctx.set_fill_rule(cairo.FILL_RULE_EVEN_ODD)
    ctx.set_line_cap(cairo.LINE_CAP_BUTT)
    ctx.set_line_join(cairo.LINE_JOIN_MITER)
    ctx.set_line_width(0)
    ctx.translate(-w["x"], -w["y"])
    ctx.set_source_rgb(*rgb(SCENE["background"]))
    ctx.rectangle(w["x"], w["y"], w["w"], w["h"])
    ctx.fill()
    # ya vienen en orden de dibujo: por capa y, dentro de cada capa, por z
    for e in SCENE["elements"]:
        ctx.save()
        tr = e.get("transform")
        if tr:
            px, py = tr["pivot"]
            ctx.translate(px + tr["dx"], py + tr["dy"]); ctx.rotate(math.radians(tr["rot"])); ctx.scale(tr["sx"], tr["sy"]); ctx.translate(-px, -py)
        ctx.new_path()
        shape(ctx, e)
        a = e.get("alpha", 1)
        if e["type"] == "stroke":
            # a line: its width, cut square at both ends, rounded at the bends
            ctx.set_source_rgba(*rgb(e["fill"]), a)
            ctx.set_line_width(e["params"]["w"]); ctx.set_line_cap(cairo.LINE_CAP_BUTT); ctx.set_line_join(cairo.LINE_JOIN_ROUND)
            ctx.stroke()
        else:
            st = e.get("stroke")
            if e["fill"] != "none":
                g = e.get("gradient")
                if g:
                    if g["kind"] == "radial":
                        pat = cairo.RadialGradient(g["x1"], g["y1"], 0, g["x1"], g["y1"], math.hypot(g["x2"] - g["x1"], g["y2"] - g["y1"]))
                    else:
                        pat = cairo.LinearGradient(g["x1"], g["y1"], g["x2"], g["y2"])
                    pat.add_color_stop_rgba(0, *rgb(g["from"]), a); pat.add_color_stop_rgba(1, *rgb(g["to"]), a)
                    ctx.set_source(pat)
                else:
                    ctx.set_source_rgba(*rgb(e["fill"]), a)
                ctx.fill_preserve() if st else ctx.fill()
            if st:
                ctx.set_source_rgba(*rgb(st["color"]), a); ctx.set_line_width(st["width"])
                ctx.set_line_cap({"round": cairo.LINE_CAP_ROUND, "square": cairo.LINE_CAP_SQUARE}.get(st["cap"], cairo.LINE_CAP_BUTT))
                ctx.set_line_join({"round": cairo.LINE_JOIN_ROUND, "bevel": cairo.LINE_JOIN_BEVEL}.get(st["join"], cairo.LINE_JOIN_MITER))
                ctx.stroke()
            ctx.new_path()
        ctx.restore()

def main():
    k = float(sys.argv[1]) if len(sys.argv) > 1 else 1.0
    w, h = SCENE["window"]["w"], SCENE["window"]["h"]
    img = cairo.ImageSurface(cairo.FORMAT_RGB24, max(1, round(w * k)), max(1, round(h * k)))
    ctx = cairo.Context(img)
    ctx.scale(k, k)
    draw(ctx)
    img.write_to_png("recreacion.png")
    for Surf, name in ((cairo.PDFSurface, "recreacion.pdf"), (cairo.SVGSurface, "recreacion.svg")):
        s = Surf(name, w, h)
        draw(cairo.Context(s))
        s.finish()
    print("Listo: recreacion.png, recreacion.pdf y recreacion.svg")

if __name__ == "__main__":
    main()
