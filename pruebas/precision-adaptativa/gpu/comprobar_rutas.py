"""Verifica la misma salida SVG completa en CPU, GPU forzada y selección automática."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory


def comprobar(programa, entrada):
    opciones = [
        ("cpu", {"RECREAR_SIN_GPU": "1"}),
        ("forzado", {"RECREAR_GPU_MIN_PX": "0"}),
        ("trozos", {"RECREAR_GPU_MIN_PX": "0", "RECREAR_GPU_TROZO_KB": "512"}),
        ("auto", {}),
    ]
    base = {k: v for k, v in os.environ.items() if k not in {
        "RECREAR_SIN_GPU", "RECREAR_GPU_MIN_PX", "RECREAR_GPU_TROZO_KB"
    }}
    # Admite la emulación en las pruebas. No sustituye la medición de una GPU física.
    base["RECREAR_GPU_SOFTWARE"] = "1"
    rutas = {}
    with TemporaryDirectory() as d:
        for modo, valores in opciones:
            salida = Path(d) / f"{modo}.svg"
            consola = subprocess.run([programa, entrada, salida], env={**base, **valores},
                                     stdout=subprocess.PIPE, check=True, timeout=3600)
            j = json.loads(consola.stdout)
            if bool(j["gpu"]) != (modo != "cpu"):
                raise ValueError(f"Comparador no disponible en {modo}")
            if j["quedan"] != 0 or j["quedan_svg"] != 0 or not salida.stat().st_size:
                raise ValueError(f"Salida incorrecta en {modo}")
            huella = hashlib.sha256(salida.read_bytes()).hexdigest()
            rutas[modo] = dict(sha256=huella, comparador=j["gpu"], quedan=j["quedan"],
                               quedan_svg=j["quedan_svg"])
            if huella != rutas["cpu"]["sha256"]:
                raise ValueError(f"SVG diferente en {modo}")
    return rutas


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("programa", type=Path, help="Ejecutable recrear_pm_gpu")
    ap.add_argument("--entrada", type=Path,
                    default=Path(__file__).resolve().parents[3] / "prueba/imagenes/openmoji_castillo.png")
    args = ap.parse_args()
    print(json.dumps(comprobar(args.programa.resolve(), args.entrada), indent=2))
