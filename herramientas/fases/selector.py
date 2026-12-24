"""Despacho óptico. Misma prueba de soporte que el motor Solapes de Recrear."""

import os
import subprocess
import sys
import tempfile
from pathlib import Path

import cv2
import numpy as np


def modelo(im):
    """Selecciona hipótesis por soporte espacial de la superficie de fondo."""
    h, w = im.shape[:2]
    if min(h, w) < 8:
        return "grafo"
    salto = max(1, int(np.sqrt(h * w / 350000)))
    muestra = im[::salto, ::salto]
    # Cambios pequeños y localmente constantes son compatibles con planos de
    # color e ilustraciones. Ante textura intensa se usa el grafo de regiones.
    vec = cv2.absdiff(muestra[:, :-1], muestra[:, 1:])
    planos = (vec.max(axis=2) <= 2).mean()
    if planos < 0.18:
        return "grafo"
    bordes = np.vstack((im[0], im[-1], im[:, 0], im[:, -1])).astype(np.int16)
    base = np.rint(np.median(bordes, axis=0)).astype(np.int16)
    distancia = np.max(abs(bordes - base), axis=1)
    campo = np.max(abs(muestra.astype(np.int16) - base), axis=2)
    if (campo <= 25).mean() < 0.04:
        return "grafo"
    # Un soporte no constante pero suave exige ajustar la variación espacial.
    if (distancia <= 22).mean() > 0.92 and (distancia <= 1).mean() < 0.80:
        return "superficie"
    if (distancia <= 2).mean() < 0.50:
        return "grafo"
    # Identificar campos grandes y repetidos con presencia en el interior,
    # diferenciándolos de un dibujo aislado o una lámina multipanel.
    y, x = np.nonzero(campo > 16)
    if not len(x):
        return "grafo"
    muestra_tinta = muestra[y, x].astype(np.int32) >> 3
    cod = (muestra_tinta[:, 0] * 32 + muestra_tinta[:, 1]) * 32 + muestra_tinta[:, 2]
    hist = np.bincount(cod, minlength=32768)
    tipos = np.count_nonzero(hist >= campo.size * 0.002)
    if tipos <= 3:
        return "contactos"
    dominante = np.argmax(hist)
    c = cod == dominante
    celdas = (y[c] * 8 // campo.shape[0]) * 8 + x[c] * 8 // campo.shape[1]
    extension = np.unique(celdas).size
    if (distancia <= 2).mean() > 0.92 and (
        extension >= 24 or (campo <= 16).mean() < 0.4
    ):
        return "soportes"
    if (distancia <= 2).mean() > 0.92 and (campo <= 16).mean() > 0.5:
        return "silueta"
    return "contactos"


def local(im):
    if getattr(sys, "frozen", False):
        raiz = Path(sys.executable).resolve().parent.parent
    else:
        raiz = Path(__file__).resolve().parents[2] / "salida" / "optico-desarrollo"
    ejecutable = raiz / "motor" / "motor.exe"
    if not ejecutable.is_file():
        raise FileNotFoundError(
            "El análisis de esta imagen necesita la carpeta motor de Recrear."
        )
    with tempfile.TemporaryDirectory(prefix="optico-base-") as tmp:
        entrada = Path(tmp) / "entrada.png"
        salida = Path(tmp) / "regiones.png"
        bien, dato = cv2.imencode(".png", im)
        if not bien:
            raise ValueError("No se pudo preparar la imagen")
        dato.tofile(entrada)
        resultado = subprocess.run(
            [str(ejecutable), str(entrada), str(salida)],
            cwd=tmp,
            env={**os.environ, "PYINSTALLER_RESET_ENVIRONMENT": "1"},
            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
            capture_output=True,
        )
        if resultado.returncode or not salida.exists():
            raise ValueError("Falló el análisis local de Solapes.")
        nombre = resultado.stdout.decode("utf8", "replace").split(maxsplit=1)[0]
        if nombre not in (
            "caras",
            "soportes",
            "grafo",
            "contactos",
            "superficie",
            "silueta",
        ):
            raise ValueError("Método de partición inesperado")
        m = cv2.imdecode(np.fromfile(salida, np.uint8), -1)
        if m is None or m.shape != im.shape[:2] or m.dtype != np.uint16:
            raise ValueError("Partición de Solapes incompatible")
        return m, nombre
