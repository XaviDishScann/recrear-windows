"""Cobertura del propietario en luz lineal y regularización sobre su contorno."""

import cv2
import numpy as np
from scipy.sparse import coo_matrix, diags
from scipy.sparse.linalg import cg

_x = np.arange(256, dtype=np.float64) / 255
_L = np.where(_x <= 0.04045, _x / 12.92, ((_x + 0.055) / 1.055) ** 2.4)
_CRUZ = cv2.getStructuringElement(cv2.MORPH_CROSS, (3, 3))


def acoplar(pos, w, dueno, rival, a, conf):
    # Laplaciano disperso entre muestras del mismo lado de una interfaz.
    # Los pesos bajan si dos observaciones fiables muestran coberturas distintas.
    ii = []
    jj = []
    for d in (1, w - 1, w, w + 1):
        j = np.searchsorted(pos, pos + d)
        i = np.flatnonzero(j < len(pos))
        j = j[i]
        k = (
            (pos[j] - pos[i] == d)
            & (np.abs(pos[i] % w - pos[j] % w) <= 1)
            & (dueno[i] == dueno[j])
            & (rival[i] == rival[j])
            & (dueno[i] != rival[i])
        )
        ii.append(i[k])
        jj.append(j[k])
    i, j = map(np.concatenate, (ii, jj))
    if len(i) == 0:
        return a, 0
    g = 0.032 / (1.0 + 60 * (a[i] - a[j]) ** 2 * np.minimum(conf[i], conf[j]))
    n = len(pos)
    W = coo_matrix((g, (i, j)), shape=(n, n)).tocsr()
    W = W + W.T
    diag = 0.16 + conf
    L = diags(diag + np.asarray(W.sum(1)).ravel()) - W
    x, estado = cg(L, diag * a, x0=a, rtol=1e-8, atol=1e-11, maxiter=70)
    if estado or not np.all(np.isfinite(x)):
        raise ArithmeticError("Sin convergencia al estimar la cobertura")
    return np.clip(x, 0.0, 1.0), len(i)


def estimar(im, m):
    h, w = m.shape
    z = im.reshape(-1, 3)
    v = m.ravel()
    pos = np.flatnonzero(cv2.morphologyEx(m, cv2.MORPH_GRADIENT, _CRUZ))
    n = len(pos)
    if n > 900000:
        raise ValueError("La frontera excede la capacidad del cálculo de cobertura.")
    yo = v[pos]
    rival = yo.copy()
    observado = _L[z[pos]]
    y, x = np.divmod(pos, w)
    alfa = np.ones(n)
    coste = np.full(n, np.inf)
    apoyo = np.zeros(n)
    normal = np.zeros((n, 2), np.int8)
    for dx, dy in ((1, 0), (0, 1), (-1, 0), (0, -1)):
        d = dy * w + dx
        util = (x + dx >= 0) & (x + dx < w) & (y + dy >= 0) & (y + dy < h)
        q = np.flatnonzero(util)
        q = q[v[pos[q] + d] != yo[q]]
        for s in (1, 2, 3):
            p = pos[q]
            ok = (
                (x[q] - s * dx >= 0)
                & (x[q] - s * dx < w)
                & (y[q] - s * dy >= 0)
                & (y[q] - s * dy < h)
                & (x[q] + (s + 1) * dx >= 0)
                & (x[q] + (s + 1) * dx < w)
                & (y[q] + (s + 1) * dy >= 0)
                & (y[q] + (s + 1) * dy < h)
            )
            q = q[ok]
            p = pos[q]
            q = q[(v[p - s * d] == yo[q]) & (v[p + (s + 1) * d] == v[p + d])]
            if not len(q):
                break
            p = pos[q]
            fondo = _L[z[p + (s + 1) * d]]
            eje = _L[z[p - s * d]] - fondo
            obs = observado[q] - fondo
            energia = (eje * eje).sum(1)
            coef = np.clip((obs * eje).sum(1) / np.maximum(energia, 1e-10), 0, 1)
            residuo = np.linalg.norm(obs - coef[:, None] * eje, axis=1)
            fuerza = np.sqrt(energia)
            err = (residuo + 0.003) / (fuerza + 0.001) + 0.012 * s
            usar = (err < coste[q]) & (fuerza > 0.035) & (err < 0.24)
            k = q[usar]
            coste[k] = err[usar]
            apoyo[k] = 1.0 / (1.0 + (err[usar] / 0.075) ** 2)
            rival[k] = v[pos[k] + d]
            alfa[k] = coef[usar]
            normal[k] = (dx, dy)
    # Mezcla incierta: acercarse al borde del píxel antes de acoplar.
    alfa = 1.0 - (1.0 - alfa) * np.minimum(1.0, 2 * apoyo)
    # La difusión no debe inventar mezcla donde el perfil ya da color puro.
    puro = (alfa == 1.0) | (alfa > 0.99) & (apoyo > 0.8)
    alfa, arcos = acoplar(pos, w, yo, rival, alfa, apoyo)
    alfa[puro] = 1.0
    return dict(
        pos=pos.astype(np.uint32),
        alfa=alfa.astype(np.float32),
        rival=rival,
        dueno=yo,
        respaldo=apoyo.astype(np.float32),
        normal=normal,
        desplazamiento=(alfa - 1.0).astype(np.float32),
        arcos=np.int64(arcos),
    )
