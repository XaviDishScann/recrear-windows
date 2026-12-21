"""Compara dos ejecuciones de prueba_fontatlas sobre las mismas páginas de cifras.

Cada JSONL debe cubrir exactamente la partición indicada. Una página leída sin
líneas cuenta como fallo. Una ejecución incompleta o dañada no produce nota.
"""
import argparse
import json
import math
from pathlib import Path
import subprocess
import sys
import tempfile


def validar(ruta, ids):
    vistos = set()
    with ruta.open(encoding="utf-8") as f:
        for n, linea in enumerate(f, 1):
            r = json.loads(linea)
            i = r["id"]
            if i in vistos or i not in ids:
                raise ValueError(f"{ruta}, línea {n}, ID repetido o ajeno a la muestra {i}")
            if "error" in r or not isinstance(r.get("af"), list):
                raise ValueError(f"{ruta}, fallo de lectura de {i}")
            for l in r["af"]:
                if (not isinstance(l["text"], str) or not isinstance(l["fam"], str)
                        or any(not math.isfinite(l[k]) for k in ("wt", "x", "y", "w", "size", "ang"))
                        or l["size"] <= 0):
                    raise ValueError(f"{ruta}, predicción inválida en {i}")
            vistos.add(i)
    if vistos != ids:
        raise ValueError(f"Faltan {len(ids - vistos)} páginas en {ruta}, entre ellas {min(ids - vistos)}")


def cifras(muestra, resultados):
    """Reutiliza el emparejamiento geométrico y el criterio de cifras publicados."""
    with tempfile.TemporaryDirectory() as d:
        entrada = Path(d) / "muestra.json"
        salida = Path(d) / "casos.json"
        entrada.write_text(json.dumps(muestra), encoding="utf-8")
        subprocess.run([sys.executable, "-I", "-X", "utf8", Path(__file__).with_name("boe_medir.py"),
                        entrada, resultados, "--salida", salida], check=True, stdout=subprocess.DEVNULL)
        casos = json.loads(salida.read_text(encoding="utf-8"))["casos"]
    if len(casos) != sum(len(m["lineas"]) for m in muestra):
        raise ValueError("El evaluador omitió líneas de la referencia")
    return [c for c in casos if sum(x.isalpha() for x in c["verdad"]) <= 1
            and sum(x.isdigit() for x in c["verdad"]) >= 2]


def comparacion(antes, despues):
    if not antes or len(antes) != len(despues):
        raise ValueError("Faltan cifras o hay un número distinto de líneas")

    def conjunta(c):
        return c["exacta"] and c["fam_ok"] and c["wt_ok"] and c["it_ok"] and c["cuerpo_err"] < 0.05

    medidas = {
        "encontrada": lambda c: True,
        "texto_exacto": lambda c: c["exacta"],
        "familia_exacta": lambda c: c["fam_ok"],
        "grosor_exacto": lambda c: c["wt_ok"],
        "cuerpo_error_menor_5_pct": lambda c: c["cuerpo_err"] < 0.05,
        "cuerpo_error_menor_10_pct": lambda c: c["cuerpo_err"] < 0.10,
        "conjunta": conjunta,
    }
    filas = {}
    por_pagina = {}
    for c in antes:
        pagina = por_pagina.setdefault(c["id"], {"lineas": 0})
        pagina["lineas"] += 1
    for nombre, acierta in medidas.items():
        a, b = [[c["encontrada"] and acierta(c) for c in cs] for cs in (antes, despues)]
        for c, x, y in zip(antes, a, b, strict=True):
            par = por_pagina[c["id"]].setdefault(nombre, [0, 0])
            par[0] += x
            par[1] += y
        filas[nombre] = {
            "antes": sum(a), "despues": sum(b),
            "antes_pct": round(100 * sum(a) / len(a), 2),
            "despues_pct": round(100 * sum(b) / len(b), 2),
            "ganadas": sum(not x and y for x, y in zip(a, b, strict=True)),
            "perdidas": sum(x and not y for x, y in zip(a, b, strict=True)),
        }
    return {"paginas": len(por_pagina), "lineas": len(antes), "aciertos": filas, "por_pagina": por_pagina}


def comparar(muestra, antes, despues, parte):
    muestra = [m for m in json.loads(muestra.read_text(encoding="utf-8")) if m["parte"] == parte]
    ids = {m["image_id"] for m in muestra}
    pares = {(m["documento"], m["pista"]) for m in muestra}
    esperados = {(m["documento"], p) for m in muestra for p in ("limpia", "digital")}
    if not ids or len(ids) != len(muestra) or len(pares) != len(muestra) or pares != esperados:
        raise ValueError("Muestra vacía, incompleta o repetida")
    for r in (antes, despues):
        validar(r, ids)
    a, b = cifras(muestra, antes), cifras(muestra, despues)
    if not a or any((x["id"], x["verdad"]) != (y["id"], y["verdad"]) for x, y in zip(a, b, strict=True)):
        raise ValueError("La referencia no contiene cifras o ha cambiado el emparejamiento")
    return {f"{p}/{parte}": comparacion([c for c in a if c["pista"] == p],
                                      [c for c in b if c["pista"] == p])
            for p in ("limpia", "digital")}


def por_debajo(informe, objetivo):
    # Aplicar el objetivo a los recuentos sin redondear el porcentaje.
    return [f"{pista}/{nombre}" for pista, r in informe.items()
            for nombre, m in r["aciertos"].items() if 100 * m["despues"] < objetivo * r["lineas"]]


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("muestra", type=Path)
    cli.add_argument("antes", type=Path)
    cli.add_argument("despues", type=Path)
    cli.add_argument("--parte", choices=("train", "holdout"), required=True)
    cli.add_argument("--objetivo", type=int, help="Porcentaje mínimo en cada medida de cada pista")
    args = cli.parse_args()
    if args.objetivo is not None and not 0 <= args.objetivo <= 100:
        cli.error("El objetivo debe estar entre 0 y 100")
    try:
        informe = comparar(args.muestra, args.antes, args.despues, args.parte)
        print(json.dumps(informe, ensure_ascii=False, indent=2))
        if args.objetivo is not None:
            fallos = por_debajo(informe, args.objetivo)
            if fallos:
                sys.exit(f"Por debajo del {args.objetivo} % en " + ", ".join(fallos))
    except (KeyError, ValueError, TypeError) as e:
        cli.error(str(e))
