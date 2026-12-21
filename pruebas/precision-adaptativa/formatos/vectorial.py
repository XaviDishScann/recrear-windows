"""Repite la apertura de vectores con distintos factores de muestreo por eje."""
from pathlib import Path
import argparse
import json
import runpy
import subprocess

import numpy as np

AQUI = Path(__file__).resolve().parent
m = runpy.run_path(str(AQUI / "medir.py"))
requerir = m["requerir"]


def medir(binario, origen, salida):
    salida.mkdir(parents=True)
    filas = []
    for lote, serie, escala in m["generar"]["lotes"]():
        verdad = np.load(origen / lote / "referencia.npy", allow_pickle=False)
        for nombre in ("carta.pdf", "carta.svg"):
            for pedido in (1, 2, 4, 8):
                carpeta = salida / f"{lote}-{nombre}-{pedido}"
                subprocess.run([binario, origen / lote / nombre, carpeta, str(pedido)], check=True)
                w, h, ppp, factor = map(int, (carpeta / "resumen.tsv").read_text().split())
                requerir((w, h) == (m["ANCHO"] * escala, m["ALTO"] * escala), "Tamaño alterado")
                requerir(ppp == (200 if nombre.endswith("pdf") else 0), "PPP alterados")
                requerir(factor in (1, 2, 4, 8) and factor <= pedido, "Factor inesperado")
                entrada = m["rgba"](carpeta / "entrada.rgba", w, h)
                requerir((entrada[:, :, 3] == 255).all(), "Salida no opaca")
                filas.append(dict(serie=serie, escala=escala, archivo=nombre, pedido=pedido, efectivo=factor,
                                  fuente=m["comparar_rgb"](entrada[:, :, :3], verdad, escala)))
    pdf = AQUI.parents[2] / "prueba/formatos/documento.pdf"
    tramos = []
    for nivel in (1, 8):
        dest = salida / f"directo-{nivel}"
        subprocess.run([binario, pdf, dest, str(nivel)], check=True)
        w, h, ppp, factor = map(int, (dest / "resumen.tsv").read_text().split())
        requerir((w, h, ppp) == (1652, 2338, 200), "Geometría alterada en PDF de texto")
        tramos.append((dest / "tramos.txt").read_bytes())
    requerir(tramos[0] and tramos[0] == tramos[1], "Lectura directa vacía o modificada")
    return {"pdf_texto": {"pedido": 8, "efectivo": factor, "tramos_iguales": True}, "filas": filas}


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("binario", type=Path)
    cli.add_argument("origen", type=Path)
    cli.add_argument("salida", type=Path)
    args = cli.parse_args()
    print(json.dumps(medir(args.binario.resolve(), args.origen, args.salida), indent=2))
