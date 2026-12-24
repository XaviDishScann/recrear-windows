"""Ejecuta las etapas nativas con datos binarios en memoria."""

import os
import struct
import subprocess
import sys
from pathlib import Path

import cv2
import numpy as np

cv2.setNumThreads(1)
cv2.ocl.setUseOpenCL(False)
CARPETA = Path(__file__).resolve().parent
BINARIOS = (
    CARPETA / "bin"
    if getattr(sys, "frozen", False)
    else CARPETA.parent / "target" / "release"
)


def motor(nombre, bgr, *args, canales=1):
    h, w = bgr.shape[:2]
    exe = BINARIOS / (nombre + (".exe" if os.name == "nt" else ""))
    entrada = struct.pack("<II", w, h) + bgr.tobytes()
    salida = subprocess.check_output(
        [str(exe), *map(str, args)],
        input=entrada,
        timeout=180,
        creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
    )
    if canales == 1:
        return np.frombuffer(salida, "<u2").reshape(h, w)
    return np.frombuffer(salida, np.uint8).reshape(h, w, canales)


def jerarquia(bgr, modo, escala):
    return motor("jerarquia", bgr, modo, escala)


def separar(m):
    """Da su propio identificador a cada componente 4-conexa de cada clase."""
    ids = np.zeros(m.shape, np.uint16)
    inicio = 0
    for valor in range(int(m.max()) + 1):
        n, componentes = cv2.connectedComponentsWithAlgorithm(
            cv2.compare(m, valor, cv2.CMP_EQ), 4, cv2.CV_32S, cv2.CCL_SAUF
        )
        if inicio + n - 1 > 65536:
            # El mapa de clases sigue representando todos los contactos.
            return m.astype(np.uint16)
        usar = componentes != 0
        ids[usar] = componentes[usar] + inicio - 1
        inicio += n - 1
    return ids
