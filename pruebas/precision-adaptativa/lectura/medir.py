"""Contrasta las dos lecturas con los evaluadores originales de tablas y cifras."""
import argparse
import json
import math
from pathlib import Path
import runpy

AQUI = Path(__file__).resolve().parent
BASE = runpy.run_path(str(AQUI / "preparar.py"))
FASE2 = BASE["FASE2"]
TABLAS = runpy.run_path(str(FASE2 / "estres-documentos/medir.py"))
CIFRAS = runpy.run_path(str(FASE2 / "cifras_comparar.py"))


def caja(linea):
    # Las capturas incluyen el rectángulo del detector. En prueba_fontatlas
    # solo se publica la línea base. Su caja usa la convención de boe_medir.
    if "caja" in linea:
        b = linea["caja"]
    else:
        x, y = linea["x"], linea["y"]
        c, s = math.cos(linea["ang"]), math.sin(linea["ang"])
        puntos = [(x + c*u - s*v, y + s*u + c*v)
                  for u in (0, max(1, linea["w"])) for v in (-0.8*linea["size"], 0.2*linea["size"])]
        xx, yy = zip(*puntos)
        b = [min(xx), min(yy), max(xx), max(yy)]
    if not all(math.isfinite(v) for v in b) or len(b) != 4 or b[0] >= b[2] or b[1] >= b[3]:
        raise ValueError("Caja de lectura inválida")
    return b


def panel(verdad, ruta):
    CIFRAS["validar"](ruta, set(verdad))
    informe = {}
    for pagina in map(json.loads, ruta.read_text(encoding="utf-8").splitlines()):
        i = pagina["id"]
        leidas = [dict(texto=l["text"], fuente=l["fam"], caja=caja(l)) for l in pagina["af"]]
        informe[i] = TABLAS["lectura"](verdad[i]["celdas"], leidas)
    informe["total"] = {k: sum(r[k] for r in informe.values()) for k in next(iter(informe.values()))}
    return informe


def errores(paginas, lectura):
    casos = CIFRAS["cifras"](paginas, lectura)
    return {
        "errores": sum(c["errores"] for c in casos),
        "caracteres": sum(c["letras"] for c in casos),
    }


def evaluar(datos, capturas):
    verdad = json.loads((datos / "panel/verdad.json").read_text(encoding="utf-8"))
    if set(verdad) != {v[0] for v in TABLAS["CASOS"]} or any(len(v["celdas"]) != 20 for v in verdad.values()):
        raise ValueError("Panel incompleto")
    reserva = datos / "reserva/verdad.json"
    paginas = json.loads(reserva.read_text(encoding="utf-8"))
    if {x["image_id"] for x in paginas} != BASE["RESERVA"] or len(paginas) != len(BASE["RESERVA"]):
        raise ValueError("La reserva no corresponde a los índices fijados")
    return {
        "panel": {p: panel(verdad, capturas / f"panel-{p}.jsonl") for p in ("antes", "despues")},
        "reserva": CIFRAS["comparar"](reserva, capturas / "reserva-antes.jsonl",
                                      capturas / "reserva-despues.jsonl", "holdout"),
        "caracteres_reserva": {p: errores(paginas, capturas / f"reserva-{p}.jsonl")
                               for p in ("antes", "despues")},
    }


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("datos", type=Path)
    cli.add_argument("capturas", type=Path)
    args = cli.parse_args()
    print(json.dumps(evaluar(args.datos, args.capturas), ensure_ascii=False, indent=2))
