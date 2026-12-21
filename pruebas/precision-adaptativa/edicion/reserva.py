"""Genera una segunda serie de tablas o puntúa las ediciones de ambas series."""
from pathlib import Path
import runpy
import argparse
import json

base = Path(__file__).resolve().parents[2] / "benchmarks-texto" / "fase2" / "estres-documentos"
casos = [
    ("libre", "Roboto", 16, None, 0, "269.41", "306.28"),
    ("corto", "Noto Serif", 12, 82, 3, "157,23", "157,88"),
    ("tenue", "Ubuntu", 15, 63, 6, "926.37", "732.41"),
    ("fino", "Open Sans", 11, 39, 11, "01.237,18", "75.960,43"),
]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("fuentes", type=Path)
    parser.add_argument("entrada", type=Path)
    parser.add_argument("salida", nargs="?", type=Path)
    parser.add_argument("--original", type=Path, help="Genera o evalúa también las cuatro hojas originales")
    args = parser.parse_args()
    if args.salida is None:
        motor = runpy.run_path(str(base / "generar.py"))["generar"]
        if args.original is not None:
            motor(args.fuentes, args.original)
        motor.__globals__["CASOS"] = casos
        motor(args.fuentes, args.entrada)
    else:
        evaluar = runpy.run_path(str(base / "medir.py"))["evaluar"]
        informe = {} if args.original is None else evaluar(args.original, args.salida)
        evaluar.__globals__["CASOS"] = casos
        informe.update(evaluar(args.entrada, args.salida))
        print(json.dumps(informe, indent=2))
