"""Motor de partición local de Recrear. Sin servidor ni descarga de modelos."""

import argparse
import subprocess
import sys
from pathlib import Path

import cv2
import particion


def main():
    for salida in (sys.stdout, sys.stderr):
        if salida is not None:
            salida.reconfigure(encoding="utf-8", errors="replace")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("entrada", type=Path)
    parser.add_argument("salida", type=Path)
    args = parser.parse_args()
    try:
        particion.ejecutar(args.entrada, args.salida)
    except (
        OSError,
        ValueError,
        cv2.error,
        subprocess.SubprocessError,
        MemoryError,
    ) as exc:
        parser.exit(1, f"No se pudo separar la imagen. {exc}\n")


if __name__ == "__main__":
    main()
