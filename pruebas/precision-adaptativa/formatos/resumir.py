"""Resumen de las dos fuentes JSON. Los sufijos JPG/JPEG se ponderan una sola vez."""
import argparse
from collections import defaultdict
from pathlib import Path
import json
import runpy

m = runpy.run_path(str(Path(__file__).with_name("medir.py")))
requerir = m["requerir"]


def resumir(datos, por_nivel):
    grupos = defaultdict(list)
    for caso in datos:
        clave = (caso["escala"], caso["archivo"])
        if por_nivel:
            clave += (caso["pedido"], caso["efectivo"])
        grupos[clave].append(caso)
    print("Escala · archivo · [pedido · efectivo] · n · % exactos · % ±8 · % tinta ±8 · MAE · F1 (%)")
    for clave, casos in sorted(grupos.items()):
        if clave[1].endswith(".jpg"):
            continue
        def n(k):
            return sum(c["fuente"][k] for c in casos)
        valores = [
            100 * n("exactos") / n("pixeles"),
            100 * n("hasta_8") / n("pixeles"),
            100 * n("tinta_hasta_8") / n("tinta"),
            n("suma_absoluta") / (n("pixeles") * 3),
            200 * n("bordes_tp") / (2 * n("bordes_tp") + n("bordes_fp") + n("bordes_fn")),
        ]
        print(*clave, len(casos), *(f"{x:.4f}" for x in valores))


def comprobar(base, vect):
    formatos = ["carta.svg", "carta.pdf", "carta.png", *(
        f"q{q}.{e}" for q in m["CALIDADES"] for e in ("jpg", "jpeg"))]
    lotes = list(m["generar"]["lotes"]())
    def clave(f):
        return f["serie"], f["escala"], f["archivo"]
    indice = {clave(f): f for f in base}
    requerir(len(indice) == len(base) and set(indice) == {
        (serie, escala, nombre) for _, serie, escala in lotes for nombre in formatos}, "Base incompleta o repetida")
    esperado = {(serie, escala, nombre, f) for _, serie, escala in lotes
                for nombre in ("carta.svg", "carta.pdf") for f in (1, 2, 4, 8)}
    requerir(len(esperado) == len(vect) and {(*clave(f), f["pedido"]) for f in vect} == esperado,
             "Comparativa incompleta o repetida")
    for f in vect:
        if f["pedido"] == 1:
            requerir(f["fuente"] == indice[clave(f)]["fuente"], "Cambió la referencia vectorial")
    for lote, serie, escala in lotes:
        for q in m["CALIDADES"]:
            a, b = (indice[serie, escala, f"q{q}.{ext}"] for ext in ("jpg", "jpeg"))
            requerir(a["sha256"] == b["sha256"] and a["fuente"] == b["fuente"], "Par desigual")
        for nombre in formatos:
            fila = indice[serie, escala, nombre]
            requerir(m["completa"](Path(lote, nombre)) == ("exportacion" in fila), "Exportación ausente o ajena")
    exportadas = [f for f in base if "exportacion" in f]
    print("Exportaciones", len(exportadas), "píxeles por vía", sum(f["fuente"]["pixeles"] for f in exportadas))
    for k in ("lienzo", "png", "resvg"):
        print("Diferencias", k, sum(f["exportacion"][k] for f in exportadas))


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("resultados", type=Path)
    cli.add_argument("vectorial", type=Path)
    args = cli.parse_args()
    base = json.loads(args.resultados.read_text(encoding="utf-8"))
    vector = json.loads(args.vectorial.read_text(encoding="utf-8"))
    comprobar(base, vector["filas"])
    resumir(base, False)
    resumir(vector["filas"], True)
