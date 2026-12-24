"""Relaciones de contacto entre placas, siluetas y anotaciones de color."""

import cv2
import numpy as np
import segmentar as s


def corregida(im):
    return s.motor("nucleos", im, canales=3)


def clave(im):
    t = im[:, :, 2].astype(np.int32)
    t <<= 8
    t += im[:, :, 1]
    t <<= 8
    t += im[:, :, 0]
    return t


def paleta(im):
    h, w = im.shape[:2]
    valores = clave(im)
    cuentas = np.bincount(valores.reshape(-1))
    relevantes = np.flatnonzero(cuentas >= max(3, h * w // 100000))
    principales = relevantes[np.argsort(-cuentas[relevantes], kind="stable")[:192]]
    if principales.size == 0:
        return None
    rgb = np.column_stack([(principales >> a) & 255 for a in (16, 8, 0)]).astype(
        np.int16
    )
    # Se indexan los colores de apoyo y se retienen los residuales aparte.
    lut = np.full(cuentas.size, len(rgb), np.uint8)
    lut[principales] = np.arange(len(rgb), dtype=np.uint8)
    q = lut[valores]
    del lut, valores
    l = len(rgb) + 1
    aristas = np.zeros((l, l), np.int64)
    for m in (q, q.T):
        z = m[:-1] != m[1:]
        e = m[:-1][z].astype(np.int32) * l + m[1:][z]
        aristas += np.bincount(e, minlength=l * l).reshape(l, l)
    aristas += aristas.T.copy()
    bordes = np.bincount(np.concatenate((q[0], q[-1], q[:, 0], q[:, -1])), minlength=l)
    return q, rgb, cuentas[principales], aristas, bordes


def papel(q, rgb, n, a, marco):
    # La primera superficie ha de tener soporte espacial además de ser frecuente.
    return int(np.argmax(n + marco[:-1] * q.size / (4 * marco.sum())))


def mapa(im, radio=18, umbral=0.02):
    datos = paleta(im)
    if datos is None:
        return np.zeros(im.shape[:2], np.uint8)
    q, rgb, n, a, _marco = datos
    i = papel(*datos)
    base = rgb[i]
    d = np.max(abs(rgb - base), axis=1)
    fondo = d <= radio
    trans = a[:-1, :-1][:, fondo].sum(axis=1)
    tinta = (
        (trans >= max(20.0, np.sqrt(q.size) * 0.5)) & (trans / n > umbral) & (d >= 80)
    )
    tabla = np.r_[fondo.astype(np.uint8) + 2 * tinta.astype(np.uint8), np.uint8(0)]
    return tabla[q]


def grupos(m):
    return cv2.connectedComponentsWithStatsWithAlgorithm(
        m.astype(np.uint8), 4, cv2.CV_32S, cv2.CCL_SAUF
    )[:3]


def relaciones(z):
    # Cada vértice es una cara conexa. Se registran contactos axiales y
    # cajas envolventes para separar un filete de un trazo independiente.
    regiones = np.zeros(z.shape, np.int32)
    clases = [-1]
    datos = [np.zeros((1, 5), np.int32)]
    for tipo in range(int(z.max()) + 1):
        n, l, stats = grupos(z == tipo)
        usar = l > 0
        regiones[usar] = l[usar] + len(clases) - 1
        clases.extend([tipo] * (n - 1))
        datos.append(stats[1:])
        del usar, l
    clases = np.array(clases)
    datos = np.vstack(datos)
    m = len(datos)
    pares = []
    for r in [regiones, regiones.T]:
        dif = r[:-1] != r[1:]
        a = r[1:][dif].astype(np.int64)
        b = r[:-1][dif].astype(np.int64)
        pares.extend([a * m + b, b * m + a])
    clave, apoyo = np.unique(np.concatenate(pares), return_counts=True)
    i, j = clave // m, clave % m
    per = np.bincount(i, weights=apoyo, minlength=m)
    return regiones, clases, datos, i, j, apoyo, per


def unir(r, estrategia=1):
    reg, c, stats, i, j, n, per = r
    x, y, w, h, area = stats.T
    p = np.arange(len(c), dtype=np.int32)
    interw = np.minimum(x[i] + w[i], x[j] + w[j]) - np.maximum(x[i], x[j])
    interh = np.minimum(y[i] + h[i], y[j] + h[j]) - np.maximum(y[i], y[j])
    cobertura = (interw.astype(np.float64) * interh) / (w[i] * h[i])
    parte = n / np.maximum(per[i], 1)
    encierra = (cobertura > 0.92) & (parte > 0.30) & (w[j] >= w[i]) & (h[j] >= h[i])
    ady = np.bincount(i, weights=n * (c[j] == 0), minlength=len(c))
    anillo = (c[i] == 0) & (c[j] == 2) & (area[i] > 0.18 * area[j]) & (area[i] > 16)
    interior = (
        (c[i] == 1)
        & (c[j] == 2)
        & (ady[j] > 0.25 * per[j])
        & (area[i] < 0.20 * area[j])
    )
    regla = (anillo if estrategia & 1 else False) | (
        interior if estrategia & 2 else False
    )
    candidatos = np.flatnonzero(encierra & regla)
    for k in candidatos[np.argsort(n[candidatos], kind="stable")]:
        p[i[k]] = j[k]
    if len(c) > 65536:
        return c[reg].astype(np.uint16)
    return p.astype(np.uint16)[reg]


def segmentar(im):
    z = mapa(corregida(im))
    return unir(relaciones(z), 3)
