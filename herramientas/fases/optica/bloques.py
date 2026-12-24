"""Reducciones por franjas. Evita promover un plano completo a enteros de 64 bits."""

import numpy as np


def contar(m, minlength=0, pesos=None):
    n = max(minlength, int(m.max(initial=0)) + 1)
    suma = np.zeros(n, dtype=np.int64 if pesos is None else np.float64)
    for y in range(0, len(m), 96):
        p = m[y : y + 96].ravel()
        w = pesos[y : y + 96].ravel() if pesos is not None else None
        suma += np.bincount(p, weights=w, minlength=n)
    return suma
