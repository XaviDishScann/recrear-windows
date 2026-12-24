"""Costes de partición locales y a dos saltos, independientes de las referencias."""

from itertools import combinations

import numpy as np
from jerarquico import consenso
from multicut import resolver


def histogramas(im, m, n):
    # Muestreo fijo solo para el descriptor de pigmento. Todas las aristas se
    # evalúan en la cuadrícula original. En parches pequeños se usa la rejilla completa.
    h = np.zeros((n + 1, 512), np.float64)
    for inicio in range(0, len(m), 256):
        z = m[inicio : inicio + 256 : 3, ::3]
        c = im[inicio : inicio + 256 : 3, ::3]
        i, j = np.nonzero(z)
        if not len(i):
            continue
        b, g, r = (c[i, j].astype(np.int32) >> 5).T
        np.add.at(h, (z[i, j], b * 64 + g * 8 + r), 1)
    return np.sqrt(h / np.maximum(1.0, h.sum(axis=1, keepdims=True)))


def optimizar(im, m, nivel):
    n = int(m.max())
    if n > 768 or not nivel["pares"]:
        return nivel["propuesta"], dict(
            motivo="sin contactos o grafo fuera de capacidad"
        )
    hist = histogramas(im, m, n)
    vec = [set() for _ in range(n + 1)]
    locales = []
    for r in nivel["pares"]:
        a, b = r["a"], r["b"]
        vec[a].add(b)
        vec[b].add(a)
        afinidad = hist[a] @ hist[b]
        # El anclaje visual crece con la longitud, sin anular evidencia distante.
        margen = 0.45 - r["saliencia"] + 0.28 * afinidad**2
        coste = round(100 * margen * min(12.0, r["longitud"] ** 0.5))
        locales.append((a, b, coste if coste != 0 else -1))
    extra = set()
    for vecinos in vec:
        for a, b in combinations(sorted(vecinos), 2):
            if b not in vec[a]:
                extra.add((a, b))
    lejanos = []
    for a, b in sorted(extra):
        sim = hist[a] @ hist[b]
        if sim > 0.86 or sim < 0.1:
            lejanos.append((a, b, round(18 * (sim - 0.6))))
    tabla, estado = resolver(n, locales, lejanos)
    seguro = consenso(tabla, nivel["pares"])
    estado.update(
        pesos_locales=locales,
        pesos_lejanos=lejanos,
        tabla=tabla.tolist(),
        aceptada=seguro.tolist(),
    )
    return seguro[m], estado
