"""Empaqueta Solapes para Windows x64 con sus tres programas Rust y sus licencias."""

import argparse
import os
import sys
from pathlib import Path

import PyInstaller.__main__

BASE = Path(__file__).resolve().parent
TARGET = BASE / "target"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--destino",
        type=Path,
        default=TARGET / "dist",
        help="Carpeta donde se creará el subdirectorio motor.",
    )
    destino = parser.parse_args().destino.resolve()
    if os.name != "nt" or sys.version_info[:2] != (3, 12) or sys.maxsize <= 2**32:
        parser.error("Usa Python 3.12 de 64 bits para Windows.")
    if (destino / "motor").exists():
        parser.error("La carpeta motor ya existe. Elige otra ubicación con --destino.")

    trabajo = TARGET / "paquete"
    trabajo.mkdir(parents=True, exist_ok=True)
    argumentos = [
        "--onedir",
        "--console",
        "--noupx",
        "--name",
        "motor",
        "--paths",
        str(BASE / "python"),
        "--log-level",
        "WARN",
        "--distpath",
        str(destino),
        "--workpath",
        str(trabajo),
        "--specpath",
        str(trabajo),
    ]
    for nombre in ("jerarquia", "nucleos", "oclusiones"):
        ruta = TARGET / "release" / f"{nombre}.exe"
        if not ruta.is_file():
            parser.error(f"Falta {ruta}. Compila primero los binarios de Rust.")
        argumentos.extend(["--add-binary", f"{ruta}:bin"])

    sitio = Path(sys.prefix) / "Lib" / "site-packages"
    datos = (
        (Path(sys.base_prefix) / "LICENSE.txt", "python"),
        (next(sitio.glob("numpy-*.dist-info/licenses"), None), "numpy"),
        (sitio / "cv2" / "LICENSE.txt", "opencv"),
        (sitio / "cv2" / "LICENSE-3RD-PARTY.txt", "opencv"),
    )
    for recurso, licencia in datos:
        if recurso is None or not recurso.exists():
            parser.error(
                f"Falta la licencia de {licencia}. Comprueba el entorno virtual."
            )
        argumentos.extend(["--add-data", f"{recurso}:licencias/{licencia}"])

    PyInstaller.__main__.run([*argumentos, str(BASE / "python" / "motor.py")])


if __name__ == "__main__":
    main()
