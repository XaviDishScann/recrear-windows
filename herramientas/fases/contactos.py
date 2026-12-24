"""Tramos de contacto entre dos regiones visibles. Solo necesita BGR8 y el mapa.

Las coordenadas [x,y] son esquinas de píxeles. El origen está arriba a la izquierda.
Un paso R, D, L o U recorre un lado de longitud 1 hacia la derecha, abajo, izquierda
o arriba. Cada lado separa dos píxeles ortogonales. Se excluye el fondo (etiqueta 0).
La caja [x0,y0,x1,y1] acota los vértices, con ambos extremos incluidos.

Cada tramo es un camino maximal sin bifurcaciones para el par de etiquetas a < b.
Un cruce de grado 4 corta los caminos sin inventar una continuación diagonal.
Los ciclos puros comienzan en la primera esquina en orden de lectura. El orden
de salida es por par, luego caminos desde extremos y cruces, luego ciclos.
"""

from collections.abc import Iterator
from math import hypot

import numpy as np

_PASOS = {"R": (1, 0), "D": (0, 1), "L": (-1, 0), "U": (0, -1)}


def pares(tramo: dict) -> Iterator[tuple[tuple[int, int], tuple[int, int]]]:
    """Reconstruye los dos píxeles [x,y] de cada arista, izquierda/derecha o arriba/abajo."""
    x, y = tramo["inicio"]
    for paso in tramo["pasos"]:
        dx, dy = _PASOS[paso]
        u, v = min(x, x + dx), min(y, y + dy)
        yield ((u, v - 1), (u, v)) if dx else ((u - 1, v), (u, v))
        x += dx
        y += dy


def _aristas(mapa):
    """Clave de pareja en 32 bits y vértice menor con un bit de orientación."""
    w = mapa.shape[1]
    piezas = []
    # Limitar las máscaras temporales a bloques de aproximadamente un megapíxel.
    filas = max(1, 1_000_000 // w)
    for eje, (izq, der) in enumerate(
        ((mapa[:-1], mapa[1:]), (mapa[:, :-1], mapa[:, 1:]))
    ):
        for fila in range(0, len(izq), filas):
            a, b = izq[fila : fila + filas], der[fila : fila + filas]
            y, x = np.nonzero((a != b) & (a != 0) & (b != 0))
            if not y.size:
                continue
            l, r = a[y, x], b[y, x]
            clave = (np.minimum(l, r).astype(np.uint32) << 16) | np.maximum(l, r)
            # Un cambio de fila separa píxeles por un lado horizontal.
            origen = (y + fila + 1 - eje) * (w + 1) + x + eje
            piezas.append((clave, 2 * origen + eje))
    if not piezas:
        return
    claves, lados = (np.concatenate(col) for col in zip(*piezas, strict=True))
    del piezas
    orden = np.lexsort((lados, claves))
    claves, lados = claves[orden], lados[orden]
    del orden
    fin = np.r_[np.flatnonzero(claves[1:] != claves[:-1]) + 1, len(claves)]
    i = 0
    for j in fin:
        clave = int(claves[i])
        yield clave >> 16, clave & 65535, lados[i:j]
        i = j


def _tramos(lados, ancho):
    """Visita cada arista una vez, eliminándola de ambos extremos al consumirla."""
    vecinos = {}
    for lado in lados.tolist():
        u = lado >> 1
        v = u + (ancho if lado & 1 else 1)
        vecinos.setdefault(u, []).append(v)
        vecinos.setdefault(v, []).append(u)
    grado = {u: len(v) for u, v in vecinos.items()}
    puntos = sorted(vecinos)
    for ciclos in (False, True):
        for inicio in puntos:
            if (grado[inicio] == 2) != ciclos:
                continue
            while vecinos[inicio]:
                puntos_tramo = [inicio]
                u = inicio
                while vecinos[u]:
                    v = vecinos[u].pop(0)
                    vecinos[v].remove(u)
                    puntos_tramo.append(v)
                    u = v
                    if grado[u] != 2 or u == inicio:
                        break
                yield puntos_tramo, grado[inicio], grado[u]


def _continuidad(x, y, ciclo):
    """Alineación media de tangentes secantes en [0,1]. Un solo lado carece de evidencia."""
    n = len(x) - 1
    if n < 2:
        return 0.0
    # Las cuerdas de hasta tres pasos reducen el sesgo de escalera en diagonales.
    radio = min(3, max(1, n // (6 if ciclo else 4)))
    if ciclo:
        x = np.concatenate((x[-1 - radio : -1], x, x[1:radio]))
        y = np.concatenate((y[-1 - radio : -1], y, y[1:radio]))
    dx, dy = x[radio:] - x[:-radio], y[radio:] - y[:-radio]
    longitud = np.hypot(dx, dy)
    cos = (dx[radio:] * dx[:-radio] + dy[radio:] * dy[:-radio]) / (
        longitud[radio:] * longitud[:-radio]
    )
    return float(np.clip(0.5 + 0.5 * cos.mean(), 0, 1))


def _describir(im, mapa, a, b, vertices, gi, gf):
    y, x = np.divmod(np.asarray(vertices, dtype=np.int64), mapa.shape[1] + 1)
    dx, dy = np.diff(x), np.diff(y)
    # Ordenamiento de índices con código -2,-1,+1,+2 para U,L,R,D.
    pasos = (
        np.frombuffer(b"UL?RD", dtype=np.uint8)[dx + 2 * dy + 2]
        .tobytes()
        .decode("ascii")
    )
    u, v = np.minimum(x[:-1], x[1:]), np.minimum(y[:-1], y[1:])
    i, j = v - np.abs(dx), u - np.abs(dy)
    # Orientar las diferencias siempre de la etiqueta a a la etiqueta b.
    delta = im[v, u].astype(np.int16) - im[i, j]
    delta[mapa[v, u] == a] *= -1
    salto = np.abs(delta).max(axis=1)
    masa = int(np.abs(delta).sum())
    n = len(pasos)
    cerrado = vertices[0] == vertices[-1]
    return {
        "a": a,
        "b": b,
        "inicio": [int(x[0]), int(y[0])],
        "fin": [int(x[-1]), int(y[-1])],
        "pasos": pasos,
        "aristas": n,
        "caja": [int(x.min()), int(y.min()), int(x.max()), int(y.max())],
        "cerrado": cerrado,
        "grado_inicio": gi,
        "grado_fin": gf,
        "contraste_medio": float(salto.mean()),
        "gradiente_medio": float(np.linalg.norm(delta, axis=1).mean()),
        "continuidad": _continuidad(x, y, cerrado),
        "coherencia": float(np.abs(delta.sum(axis=0)).sum()) / masa if masa else 0.0,
        "sin_contraste": int(np.count_nonzero(salto == 0)),
        "rectitud": hypot(int(x[-1] - x[0]), int(y[-1] - y[0])) / n,
    }


def extraer(im: np.ndarray, mapa: np.ndarray) -> list[dict]:
    """Devuelve una lista JSON determinista. Los identificadores empiezan en 1.

    contraste_medio y gradiente_medio miden las normas L∞ y L2 del cambio BGR
    por paso axial. coherencia es la razón entre el cambio acumulado neto de
    a hacia b y la variación total (L1). sin_contraste cuenta pares BGR iguales.
    continuidad evalúa tangentes y rectitud es la cuerda dividida por la longitud.
    Los grados se calculan solo entre las aristas del mismo par de etiquetas.
    """
    if (
        not isinstance(im, np.ndarray)
        or not isinstance(mapa, np.ndarray)
        or mapa.dtype != np.uint16
        or mapa.ndim != 2
        or not mapa.size
        or im.dtype != np.uint8
        or im.shape != (*mapa.shape, 3)
    ):
        raise ValueError(
            "Se espera una imagen BGR uint8 y un mapa uint16 de igual tamaño."
        )
    salida = []
    for a, b, lados in _aristas(mapa):
        total = 0
        for puntos, gi, gf in _tramos(lados, mapa.shape[1] + 1):
            tramo = _describir(im, mapa, a, b, puntos, gi, gf)
            total += tramo["aristas"]
            salida.append({"id": len(salida) + 1, **tramo})
        if total != len(lados):
            raise RuntimeError("El recorrido no conserva la cantidad de contactos.")
    return salida
