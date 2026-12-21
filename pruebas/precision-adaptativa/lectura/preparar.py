"""Genera el panel y una reserva nueva con los generadores publicados."""
import argparse
import json
from pathlib import Path
import subprocess
import sys

FASE2 = Path(__file__).resolve().parents[2] / "benchmarks-texto" / "fase2"
RESERVA = {f"c_{k:03d}_{p}" for k in (49, 51, 53, 55) for p in ("limpia", "digital")}


def preparar(fuentes, salida):
    def ejecutar(script, *args):
        subprocess.run([sys.executable, "-I", "-X", "utf8", FASE2 / script, fuentes, *args], check=True)

    panel, reserva = salida / "panel", salida / "reserva"
    ejecutar("estres-documentos/generar.py", panel)
    ejecutar("cifras_generar.py", reserva, "--n", "56", "--parte", "holdout")
    archivo = reserva / "muestra.json"
    datos = json.loads(archivo.read_text(encoding="utf-8"))
    referencia = [m for m in datos if m["image_id"] in RESERVA]
    if len(referencia) != 8 or {x["image_id"] for x in referencia} != RESERVA:
        raise ValueError("Reserva incompleta o duplicada")
    (reserva / "verdad.json").write_text(json.dumps(referencia, ensure_ascii=False), encoding="utf-8")
    # El proceso de lectura recibe los identificadores y el archivo, sin las respuestas.
    for carpeta in (panel, reserva):
        ruta = carpeta / "muestra.json"
        casos = referencia if carpeta == reserva else json.loads(ruta.read_text(encoding="utf-8"))
        entradas = [{k: fila[k] for k in ("image_id", "archivo")} for fila in casos]
        ruta.write_text(json.dumps(entradas, ensure_ascii=False, indent=2), encoding="utf-8")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("fuentes", type=Path)
    cli.add_argument("salida", type=Path)
    args = cli.parse_args()
    preparar(args.fuentes, args.salida)
