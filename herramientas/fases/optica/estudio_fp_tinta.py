"""Funciones de estudio_fp_tinta. Adaptadas del piloto de superficies de Recrear."""

import cv2
import numpy as np

from .vegetacion import _LIN


def _frontera(m):
    elem = cv2.getStructuringElement(cv2.MORPH_CROSS, (3, 3))
    y, x = np.nonzero(cv2.morphologyEx(m, cv2.MORPH_GRADIENT, elem))
    h, w = m.shape
    ok = (y >= 3) & (x >= 3) & (y < h - 3) & (x < w - 3)
    return y[ok], x[ok]


def _prueba(im, m, indices=None):
    y, x = _frontera(m) if indices is None else indices
    etiqueta = m[y, x]
    punto = _LIN[im[y, x]]
    mejor = np.full(len(x), np.inf)
    error = np.full(len(x), np.inf)
    cobertura = np.zeros(len(x))
    destino = etiqueta.copy()
    for dy, dx in [(1, 0), (0, 1), (1, 1), (1, -1)]:
        for radio in (1, 2):
            a, b = m[y - dy * radio, x - dx * radio], m[y + dy * radio, x + dx * radio]
            k = np.flatnonzero((a != b) & ((a == etiqueta) | (b == etiqueta)))
            i, j = y[k], x[k]
            f = _LIN[im[i - dy * radio, j - dx * radio]]
            g = _LIN[im[i + dy * radio, j + dx * radio]]
            d = g - f
            l = np.maximum(np.sum(d * d, axis=1), 0.01)
            t = np.sum((punto[k] - f) * d, axis=1) / l
            resid = np.linalg.norm(punto[k] - f - t[:, None] * d, axis=1)
            coste = resid + 0.28 * (dy * dy + dx * dx) * radio + 7 / np.sqrt(l)
            q = (l > 100) & (t > -0.05) & (t < 1.05) & (coste < mejor[k])
            z = k[q]
            mejor[z] = coste[q]
            error[z] = resid[q]
            cobertura[z] = np.where(a[z] == etiqueta[z], t[q], 1 - t[q])
            destino[z] = np.where(a[z] == etiqueta[z], b[z], a[z])
    return y, x, etiqueta, destino, cobertura, error


def _prueba2(im, m):
    y, x, etiqueta, destino, cobertura, error = _prueba(im, m)
    vec = np.stack([m[y + dy, x + dx] for dy, dx in ((0, -1), (0, 1), (1, 0), (-1, 0))])
    apoyo = (vec == destino).sum(axis=0)
    (vec == etiqueta).sum(axis=0)
    interno = (etiqueta > 0) & (destino > 0)
    for modo, cond in [("interior", interno), ("ampliar", (etiqueta == 0))]:
        for umbral in [0.49, 0.55, 0.7]:
            for n in [1, 2, 3]:
                for tol in [1.5, 5]:
                    k = cond & (cobertura > umbral) & (error < tol) & (apoyo >= n)
                    yield f"{modo}_{umbral}_{tol}_{n}", y[k], x[k], destino[k]
    for n in [2, 3]:
        for umbral in [0.46, 0.5, 0.6, 0.7]:
            k = interno & (cobertura > umbral) & (error < 2) & (apoyo >= n)
            j = (
                (etiqueta == 0)
                & (destino > 0)
                & (cobertura > 0.54)
                & (error < 2)
                & (apoyo >= 1)
            )
            k |= j
            yield f"ambos_{n}_{umbral}", y[k], x[k], destino[k]


def _ensayar(im, m):
    y, x, etiqueta, destino, cobertura, error = _prueba(im, m)
    vec = np.stack(
        [
            m[y + dy, x + dx]
            for dy, dx in (
                (0, -1),
                (0, 1),
                (1, 0),
                (-1, 0),
                (-1, -1),
                (-1, 1),
                (1, -1),
                (1, 1),
            )
        ]
    )
    apoyo = (vec[:4] == destino).sum(axis=0)
    diag = (vec[4:] == destino).sum(axis=0)
    otro = (vec[:4] == etiqueta).sum(axis=0)
    interno = (etiqueta > 0) & (destino > 0)
    amplio = (
        (etiqueta == 0) & (destino > 0) & (apoyo >= 3) & (cobertura > 0.5) & (error < 4)
    )
    for a in [0.0, 0.25, 0.45, 0.5]:
        mayor = interno & (apoyo >= 3) & (cobertura >= a)
        yield f"mayor_{a}", y[mayor], x[mayor], destino[mayor]
    for i, criterio in enumerate(
        [diag >= 0, diag >= 2, diag >= 3, otro < 2, (diag >= 2) | (otro < 2)]
    ):
        for a in [0.55, 0.60, 0.65]:
            for e in [1.5, 5.0]:
                mayor = interno & (apoyo >= 3) & (cobertura > 0.25)
                igual = (
                    interno & (apoyo == 2) & (cobertura >= a) & (error < e) & criterio
                )
                k = mayor | igual | amplio
                yield f"cond_{i}_{a}_{e}", y[k], x[k], destino[k]
    for n in [2, 3, 4]:
        for a in [0.55, 0.60, 0.65]:
            mayor = interno & (apoyo >= 3) & (cobertura > 0.25)
            igual = interno & (apoyo == 2) & (cobertura >= a) & (error < 1.5)
            k = mayor | igual
            aux = m.copy()
            aux[y[k], x[k]] = destino[k]
            vecinos = np.stack(
                [aux[y + dy, x + dx] for dy, dx in ((0, -1), (0, 1), (1, 0), (-1, 0))]
            )
            k = mayor | (igual & ((vecinos == destino).sum(axis=0) >= n)) | amplio
            yield f"mutua_{n}_{a}", y[k], x[k], destino[k]


def _optico(im, m):
    y, x, etiqueta, destino, cobertura, error = _prueba(im, m)
    direcciones = ((0, -1), (0, 1), (1, 0), (-1, 0), (-1, -1), (-1, 1), (1, -1), (1, 1))
    vec = np.stack([m[y + dy, x + dx] for dy, dx in direcciones])
    apoyo = (vec[:4] == destino).sum(axis=0)
    diag = (vec[4:] == destino).sum(axis=0)
    otro = (vec[:4] == etiqueta).sum(axis=0)
    interno = (etiqueta > 0) & (destino > 0)
    base = (destino > 0) & (apoyo >= 3) & (cobertura > 0.5) & (error < 7)
    k = np.flatnonzero(interno & (apoyo == 2) & (otro == 2))
    vecinos = np.stack([im[y[k] + dy, x[k] + dx] for dy, dx in direcciones])
    muestra = im[y[k], x[k]]
    estable = (np.all(vecinos == muestra, axis=2)).sum(axis=0)
    primaria = np.flatnonzero(base)
    for n in [0, 1, 2, 3]:
        for t in [0, 0.1, 0.2, 0.3]:
            # Descartar ejes cuyo extremo podría pertenecer a un tercer pigmento
            q = (
                (error[k] < 1.5)
                & (diag[k] >= n)
                & (cobertura[k] > 0.60)
                & (cobertura[k] <= 1 - t)
                & (estable == 0)
            )
            s = np.r_[primaria, k[q]]
            yield f"mixta_{n}_{t}", y[s], x[s], destino[s]
    for a in [0.5, 0.56, 0.62]:
        for r in [1, 2]:
            for n in [1, 2, 3]:
                s = base | (
                    interno
                    & (apoyo == 2)
                    & (diag >= n)
                    & (error <= r)
                    & (cobertura >= a)
                )
                aux = m.copy()
                aux[y[s], x[s]] = destino[s]
                vecinos = np.stack([aux[y + dy, x + dx] for dy, dx in direcciones[:4]])
                s = base | (s & ((vecinos == destino).sum(axis=0) >= 2))
                yield f"mixto_{a}_{r}_{n}", y[s], x[s], destino[s]
    yield "solo_base", y[base], x[base], destino[base]


def _ajuste(im, m, indices=None):
    y, x, a, b, t, residuo = _prueba(im, m, indices)
    direcciones = ((0, -1), (0, 1), (1, 0), (-1, 0), (-1, -1), (-1, 1), (1, -1), (1, 1))
    vecinos = np.stack([m[y + dy, x + dx] for dy, dx in direcciones])
    apoyo = (vecinos[:4] == b).sum(axis=0)
    diagonal = (vecinos[4:] == b).sum(axis=0)
    # Tres votos: evitar recortar el soporte con un ajuste solo interior.
    base = (b > 0) & (apoyo >= 3) & (t > 0.50) & (residuo < 7)
    # Dos votos: exigir contraste fotométrico y estabilidad del vecindario.
    par = (
        (a > 0)
        & (b > 0)
        & (apoyo == 2)
        & (diagonal >= 1)
        & (t >= 0.62)
        & (residuo <= 1)
    )
    q = par | base
    temporal = m.copy()
    temporal[y[q], x[q]] = b[q]
    k = np.flatnonzero(par)
    u, v = y[k], x[k]
    votos = np.stack([temporal[u + dy, v + dx] for dy, dx in direcciones[:4]])
    k = k[(votos == b[k]).sum(axis=0) >= 2]
    return y, x, a, b, t, residuo, apoyo, diagonal, base, k


def mejorar(im, m):
    """Refina una partición de pigmentos BGR8 y etiquetas uint16 ya calculada."""
    y, x, _, b, _, _, _, _, base, k = _ajuste(im, m)
    base[k] = True
    salida = m.copy()
    salida[y[base], x[base]] = b[base]
    return salida


def _iteraciones(im, m, pasos):
    """Tras la primera pasada solo cambian las propuestas a distancia <= 3.

    Usar una corona adicional para el voto simultáneo. El borde del lienzo
    conserva los mismos tres píxeles protegidos que en la pasada completa.
    """
    salida = m.copy()
    h, w = m.shape
    ventana = None
    activas = None
    for paso in range(pasos):
        y, x, _, b, _, _, _, _, base, k = _ajuste(im, salida, ventana)
        base[k] = True
        if activas is not None:
            base &= activas
        u, v = y[base], x[base]
        salida[u, v] = b[base]
        yield salida
        if not len(u):
            for _ in range(paso + 1, pasos):
                yield salida
            return
        actual = (u * w + v)[:, None]
        offsets = np.array([i * w + j for i in range(-4, 5) for j in range(-4, 5)])
        yy, xx = np.divmod(np.unique(actual + offsets), w)
        ok = (yy >= 3) & (xx >= 3) & (yy < h - 3) & (xx < w - 3)
        yy, xx = yy[ok], xx[ok]
        frontera = np.zeros(len(xx), bool)
        for a, b in ((0, -1), (0, 1), (1, 0), (-1, 0)):
            frontera |= salida[yy, xx] != salida[yy + a, xx + b]
        ventana = yy[frontera], xx[frontera]
        halo = np.array([i * w + j for i in range(-3, 4) for j in range(-3, 4)])
        activas = np.isin(ventana[0] * w + ventana[1], (actual + halo).ravel())


def refinar(im, m, pasos=3):
    """Aplica el ajuste de pigmentos de manera determinista hasta pasos veces."""
    if pasos < 1:
        raise ValueError("Se necesita al menos una pasada")
    for resultado in _iteraciones(im, m, pasos):
        pass
    return resultado
