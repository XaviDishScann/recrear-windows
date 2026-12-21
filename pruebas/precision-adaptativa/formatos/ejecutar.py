"""Prueba sin interfaz de apertura, recreación, exportación y relectura."""
import argparse
from pathlib import Path
import subprocess


def completa(imagen):
    """Una exportación por contenido. A 2× solo el JPEG de mayor pérdida."""
    grupo = imagen.parent.name
    if grupo not in ("s9317-x1", "s9317-x2"):
        return False
    return imagen.name in {"carta.png", "carta.pdf", "carta.svg", "q27.jpeg"} or (
        grupo == "s9317-x1" and imagen.name in {"q67.jpg", "q96.jpeg"}
    )


def ejecutar(binario, origen, salida):
    for grupo in sorted(origen.iterdir(), reverse=True):
        carpeta = salida / grupo.name
        carpeta.mkdir(parents=True)
        for imagen in sorted(grupo.iterdir()):
            if imagen.suffix == ".npy":
                continue
            print(grupo.name, imagen.name, flush=True)
            args = [binario, imagen, carpeta / imagen.name]
            if not completa(imagen):
                args.append("--solo-abrir")
            subprocess.run(args, check=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sonda", type=Path)
    parser.add_argument("origen", type=Path)
    parser.add_argument("salida", type=Path)
    args = parser.parse_args()
    ejecutar(args.sonda.resolve(), args.origen, args.salida)
