"""Recalcula los agregados desde cada par de dibujos y comprueba la cobertura."""
import argparse
from pathlib import Path
import json


def resumir(casos, local=False):
    if not casos or (not local and len(casos) != 192) or any(d["i"] != i for i, d in enumerate(casos)):
        raise ValueError("Se requiere la serie completa en su orden original")
    for d in casos:
        objetivo = d["objetivo"]
        totales = [d[k] for k in ("antes", "base", "candidato")]
        if (len(objetivo) != 3 or any(type(x) is not int or x < 0 for x in objetivo + totales)
                or not objetivo[0] or any(a > b for a, b in zip(objetivo, totales))):
            raise ValueError("Errores RGB imposibles o sin cambio de referencia")
        if type(d["activo"]) is not bool or (not d["activo"] and
                (objetivo[1] != objetivo[2] or totales[1] != totales[2])):
            raise ValueError("Una alternativa inactiva no puede cambiar los píxeles")

    def mide(k, j):
        return {
            "error": sum(d[k] for d in casos),
            "error_objetivo": sum(d["objetivo"][j] for d in casos),
            "mitad": sum(2 * d[k] <= d["antes"] and
                         2 * d["objetivo"][j] <= d["objetivo"][0] for d in casos),
            "exactos": sum(d[k] == 0 for d in casos),
        }

    return {
        "n": len(casos),
        "activo": sum(d["activo"] for d in casos),
        "mejora": sum(d["candidato"] < d["base"] for d in casos),
        "empeora": sum(d["candidato"] > d["base"] for d in casos),
        "base": mide("base", 1),
        "candidato": mide("candidato", 2),
    }


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--local", action="store_true", help="Permite una serie de longitud personalizada")
    cli.add_argument("datos", nargs="+", type=Path)
    args = cli.parse_args()
    for ruta in args.datos:
        print(ruta, json.dumps(resumir(json.loads(ruta.read_text(encoding="utf8")), args.local)))
