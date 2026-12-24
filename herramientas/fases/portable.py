"""Empaquetado local. Verificar uno por uno todos los archivos del ZIP."""

import argparse
import hashlib
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile


def digesto(stream):
    return hashlib.file_digest(stream, "sha256").hexdigest()


def crear(d, archivo):
    if archivo.exists() or d.resolve() in archivo.resolve().parents:
        raise ValueError("Elige una ruta nueva fuera de la distribución")
    for p in [
        "Recrear.exe",
        "optico/optico.exe",
        "motor/motor.exe",
        "LEEME-OPTICO.txt",
    ]:
        if not (d / p).is_file():
            raise FileNotFoundError(p)
    carpeta = d.name if (d / "LEEME.txt").is_file() and d.name.startswith("Recrear-") else "Recrear-Optico"
    ficheros = {}
    for p in d.rglob("*"):
        if p.is_symlink() or p.is_junction():
            raise ValueError("Enlace inesperado")
        if p.is_file():
            ficheros[carpeta + "/" + p.relative_to(d).as_posix()] = p
    with ZipFile(archivo, "x", compression=ZIP_DEFLATED, compresslevel=3) as z:
        for k, p in sorted(ficheros.items()):
            z.write(p, k)
    with ZipFile(archivo) as z:
        if sorted(ficheros) != z.namelist():
            raise ValueError("Inventario incompleto")
        for k, p in ficheros.items():
            with p.open("rb") as a, z.open(k) as b:
                if digesto(a) != digesto(b):
                    raise ValueError("Error al verificar " + k)
    with archivo.open("rb") as f:
        sha = digesto(f)
    with archivo.with_suffix(".zip.sha256").open("x", encoding="ascii") as f:
        f.write(sha + "  " + archivo.name + "\n")
    print(archivo, len(ficheros), archivo.stat().st_size, sha)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("directorio", type=Path)
    parser.add_argument("destino", type=Path)
    args = parser.parse_args()
    crear(args.directorio, args.destino)
