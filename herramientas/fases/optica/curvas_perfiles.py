"""Funciones de curvas_perfiles. Adaptadas del piloto de superficies de Recrear."""

import cv2
import numpy as np

from .estudio_fp_consenso import DIRECCIONES, SIMPLE, codigo
from .vegetacion import _LIN


def _consenso(im, m, y, x, a, b):
    """Proyectar la muestra central sobre secantes de longitud 2, 4 y 6.

    Por perfil se ajusta C = (1-alfa) A + alfa B en luz lineal. El cuartil
    inferior de alfa permite descartar estimaciones aisladas de cobertura alta.
    Los perfiles coincidentes de distintos radios están correlacionados.
    """
    centro = _LIN[im[y, x]]
    votos = []
    for dy, dx in DIRECCIONES:
        lados = (m[y + dy, x + dx] == b) & (m[y - dy, x - dx] == a)
        for d in (1, 2, 3):
            u, v = y + dy * d, x + dx * d
            l, r = y - dy * d, x - dx * d
            A, B = _LIN[im[l, r]], _LIN[im[u, v]]
            diff = B - A
            mag = (diff**2).sum(1)
            alfa = ((centro - A) * diff).sum(1) / np.maximum(0.01, mag)
            residuo = np.linalg.norm(centro - A - alfa[:, None] * diff, axis=1)
            bien = (
                lados
                & (m[u, v] == b)
                & (m[l, r] == a)
                & (mag > 400)
                & (alfa > -0.1)
                & (alfa < 1.1)
                & (residuo <= 1.5)
            )
            votos.append(np.where(bien, alfa, 2.0))
    votos = np.stack(votos)
    n = (votos < 2).sum(0)
    inferior = np.sort(votos, axis=0)[n // 4, np.arange(len(y))]
    return (n >= 2) & (inferior >= 0.55)


def _candidatos(im, m):
    h, w = m.shape
    cruz = cv2.getStructuringElement(cv2.MORPH_CROSS, (3, 3))
    y, x = np.nonzero(cv2.morphologyEx(m, cv2.MORPH_GRADIENT, cruz))
    k = (y >= 4) & (x >= 4) & (y < h - 4) & (x < w - 4)
    y, x = y[k], x[k]
    a = m[y, x]
    n = np.stack([m[y + dy, x + dx] for dy, dx in DIRECCIONES])
    b = n[(n != a).argmax(0), np.arange(len(y))]
    # Proteger uniones de tres o más superficies y prohibir erosionar la silueta.
    dos = ((n == a) | (n == b)).all(0) & (b > 0) & (a != b)
    apoyo = (n[:4] == b).sum(0)
    i = np.flatnonzero(dos & (apoyo >= 2) & (apoyo < 4))
    elegidos = np.zeros(len(i), bool)
    for inicio in range(0, len(i), 32000):
        j = i[inicio : inicio + 32000]
        elegidos[inicio : inicio + 32000] = _consenso(im, m, y[j], x[j], a[j], b[j])
    i = i[elegidos]
    return y[i], x[i], a[i], b[i]


def mejorar(im, m):
    """BGR uint8 y etiquetas del piloto. Devuelve un mapa nuevo sin modificar la entrada."""
    if (
        im.shape != (*m.shape, 3)
        or im.dtype != np.uint8
        or m.ndim != 2
        or m.dtype != np.uint16
    ):
        raise ValueError(
            "Se esperaba BGR de 8 bits y mapa de 16 bits del mismo tamaño."
        )
    y, x, a, b = _candidatos(im, m)
    p = m.copy()
    # Cada fase equivale a decisiones secuenciales sin vecinos simultáneos.
    for fase in range(4):
        t = 2 * (y % 2) + (x % 2) == fase
        i, j = y[t], x[t]
        n = np.stack([p[i + dy, j + dx] for dy, dx in DIRECCIONES])
        ok = SIMPLE[codigo(n, a[t])] & SIMPLE[codigo(n, b[t])]
        ok &= ((n == a[t]) | (n == b[t])).all(0)
        ok &= (n[:4] == b[t]).sum(0) >= 2
        # Ninguna de las cuatro celdas 2×2 incidentes puede quedar en damero.
        for dy, dx in DIRECCIONES[4:]:
            ok &= ~(
                (p[i + dy, j + dx] == b[t])
                & (p[i + dy, j] != b[t])
                & (p[i, j + dx] != b[t])
            )
        p[i[ok], j[ok]] = b[t][ok]
    return p
