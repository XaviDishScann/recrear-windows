"""Funciones de estudio_fp_consenso. Adaptadas del piloto de superficies de Recrear."""

import cv2
import numpy as np

DIRECCIONES = ((-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (-1, 1), (1, -1), (1, 1))


def grupos(bits, paso):
    # Contar solo componentes en contacto admisible con el centro.
    restantes = {p for j, p in enumerate(DIRECCIONES) if bits & (1 << j)}
    n = 0
    while restantes:
        actual = [restantes.pop()]
        toca = False
        while actual:
            u, v = actual.pop()
            toca |= abs(u) + abs(v) <= paso
            ady = {p for p in restantes if abs(p[0] - u) + abs(p[1] - v) <= paso}
            restantes -= ady
            actual.extend(ady)
        n += int(toca)
    return n


SIMPLE = np.array([grupos(i, 1) == 1 and grupos(255 - i, 2) == 1 for i in range(256)])


def codigo(vec, centro):
    return np.sum(
        (vec == centro) * np.uint8(1 << np.arange(8))[:, None], axis=0, dtype=np.uint8
    )


def proyectar(antes, propuesta):
    """Aplicar solo relabelings simples. Cada color de barrido se puede serializar."""
    m = antes.copy()
    h, w = m.shape
    y, x = np.nonzero(m != propuesta)
    keep = (y > 0) & (x > 0) & (y < h - 1) & (x < w - 1)
    y, x = y[keep], x[keep]
    paridades = 2 * (y % 2) + (x % 2)
    for _ in range(64):
        cambios = 0
        for fase in range(4):
            sel = (paridades == fase) & (m[y, x] != propuesta[y, x])
            if not sel.any():
                continue
            i, j = y[sel], x[sel]
            vec = np.stack([m[i + a, j + b] for a, b in DIRECCIONES])
            a, b = m[i, j], propuesta[i, j]
            bien = SIMPLE[codigo(vec, a)] & SIMPLE[codigo(vec, b)]
            if bien.any():
                m[i[bien], j[bien]] = b[bien]
                cambios += int(bien.sum())
        if not cambios:
            break
    return m


def afinidad(im, m, escala=14, penalizacion=0.2):
    """Favorece tinta idéntica o próxima conservando continuidad y área de fondo."""
    h, w = m.shape
    f = m.copy()
    cruz = cv2.getStructuringElement(cv2.MORPH_CROSS, (3, 3))
    y, x = np.nonzero(cv2.morphologyEx(m, cv2.MORPH_GRADIENT, cruz))
    keep = (y > 0) & (x > 0) & (y < h - 1) & (x < w - 1) & (m[y, x] != 0)
    y, x = y[keep], x[keep]
    if not y.size:
        return f
    centro = im[y, x].astype(np.float32)
    d = np.stack(
        [np.sum((im[y + a, x + b] - centro) ** 2, axis=1) for a, b in DIRECCIONES[:4]]
    )
    coste = penalizacion + 1 / (1 + d / (escala**2))
    for _ in range(4):
        cambios = 0
        for fase in range(4):
            z = np.flatnonzero(2 * (y % 2) + (x % 2) == fase)
            i, j = y[z], x[z]
            vec = np.stack([f[i + a, j + b] for a, b in DIRECCIONES])
            lados = vec[:4]
            a = f[i, j]
            pesos = coste[:, z]
            votos = lados[:, None, :] == lados[None, :, :]
            apoyo = np.sum(votos * pesos[:, None, :], axis=0)
            previo = np.sum((lados == a) * pesos, axis=0)
            mejor = apoyo.argmax(axis=0), np.arange(len(z))
            b = lados[mejor]
            margen = apoyo[mejor] - previo
            # Movimiento solo en presencia de un salto débil que corta
            # tinta coincidente y si no se amplía el perímetro.
            valida = (
                (b != 0)
                & (a != b)
                & (margen > 0.15)
                & ((d[:, z] <= 9) & (lados == b)).any(axis=0)
            )
            valida &= (lados == b).sum(axis=0) >= (lados == a).sum(axis=0)
            valida &= SIMPLE[codigo(vec, a)] & SIMPLE[codigo(vec, b)]
            f[i[valida], j[valida]] = b[valida]
            cambios += int(valida.sum())
        if not cambios:
            break
    return f
