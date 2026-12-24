"""Funciones de estudio_fp_curvas. Adaptadas del piloto de superficies de Recrear."""

import cv2
import numpy as np


def _semillas(img, m):
    """Extremos de cortes entre dos etiquetas en una misma zona plana."""
    w = m.shape[1]
    semillas = []
    for eje in (0, 1):
        a = m if eje == 0 else m.T
        y, x = np.nonzero((a[:-1] != a[1:]) & (a[:-1] != 0) & (a[1:] != 0))
        i = y * w + x if eje == 0 else x * w + y
        j = i + (w if eje == 0 else 1)
        semillas.append(i[(img[i] == img[j]).all(axis=1)])
    return np.unique(np.concatenate(semillas))


def mejorar(imagen, etiquetas):
    """Propone una copia del mapa sin modificar entradas ni referencia alguna.

    Para superficies ilustradas. Recibe tres canales uint8 y mapa uint16
    con cero para el soporte. Se conservan las etiquetas y el soporte.
    """
    h, w = etiquetas.shape
    if (
        imagen.shape != (h, w, 3)
        or imagen.dtype != np.uint8
        or etiquetas.dtype != np.uint16
    ):
        raise ValueError(
            "Se requiere color de 8 bits y mapa de 16 bits del mismo tamaño."
        )
    imagen = np.ascontiguousarray(imagen)
    img = imagen.reshape(-1, 3)
    p = etiquetas.flatten()
    posiciones = _semillas(img, etiquetas)
    if not posiciones.size:
        return p.reshape(h, w)
    areas = np.bincount(p)
    vecinos = np.array([-1, 1, -w, w])
    visitado = np.zeros((h + 2, w + 2), np.uint8)
    visitado[1:-1, 1:-1] = etiquetas == 0
    opciones = cv2.FLOODFILL_MASK_ONLY | 4 | (2 << 8)
    for semilla in posiciones:
        y, x = divmod(int(semilla), w)
        if visitado[y + 1, x + 1]:
            continue
        n, _, _, (x, y, s, t) = cv2.floodFill(
            imagen, visitado, (x, y), (0, 0, 0), flags=opciones
        )
        bloque = visitado[y + 1 : y + t + 1, x + 1 : x + s + 1]
        if x == 0 or y == 0 or x + s == w or y + t == h or n > 250_000:
            bloque[bloque == 2] = 1
            continue
        filas, cols = np.nonzero(bloque == 2)
        bloque[filas, cols] = 1
        ids = (filas + y) * w + cols + x
        val, cuentas = np.unique(p[ids], return_counts=True)
        if len(val) < 2:
            continue
        # La zona es conexa y RGB constante. Cada contacto interno se
        # visita dos veces. Solo se puntúan los vecinos ajenos al soporte.
        j = (ids[:, None] + vecinos).ravel()
        externo = (img[j] != img[semilla]).any(axis=1) & (p[j] != 0)
        cortado = (p[j] != np.repeat(p[ids], 4)) & (p[j] != 0)
        internos = int(cortado[~externo].sum()) // 2
        previos = cortado[externo]
        frontera = j[externo]
        if not frontera.size:
            continue
        diferencia = img[frontera].astype(np.float64) - img[semilla]
        pesos = 1 / (1 + np.sum(diferencia**2, axis=1) / 400.0)
        apoyo = np.bincount(p[frontera], weights=pesos, minlength=areas.size)[val]
        ganador = val[apoyo.argmax()]
        # Veto a borrar una etiqueta o aumentar el perímetro o la energía.
        otros = val != ganador
        if (areas[val[otros]] <= cuentas[otros]).any():
            continue
        nuevos = p[frontera] != ganador
        if (
            nuevos.sum() > internos + previos.sum()
            or pesos[nuevos].sum() >= internos + pesos[previos].sum()
        ):
            continue
        areas[val] -= cuentas
        areas[ganador] += n
        p[ids] = ganador
    return p.reshape(h, w)
