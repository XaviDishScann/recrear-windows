"""Funciones de vegetacion. Adaptadas del piloto de superficies de Recrear."""

import cv2
import numpy as np


def _lineal():
    t = np.arange(256) / 255.0
    return (
        np.where(t < 0.04045, t / 12.92, ((t + 0.055) / 1.055) ** 2.4) * 255.0
    ).astype(np.float32)


_LIN = _lineal()


def _modelo(bgr):
    h, w = bgr.shape[:2]
    x = np.linspace(-1, 1, w, dtype=np.float32)
    y = np.linspace(-1, 1, h, dtype=np.float32)
    # Ajustar una superficie de segundo grado a los bordes visibles del soporte.
    u = np.r_[x, x, np.full(h, -1.0), np.full(h, 1.0)]
    v = np.r_[np.full(w, -1.0), np.full(w, 1.0), y, y]
    borde = np.vstack((bgr[0], bgr[-1], bgr[:, 0], bgr[:, -1])).astype(np.float64)
    # Coordenadas normalizadas y ajuste robusto por recorte de extremos.
    a = np.stack((np.ones(len(u)), u, v, u * v, u * u, v * v), axis=1)
    d = np.max(abs(borde - np.median(borde, axis=0)), axis=1)
    valid = d <= max(8.0, np.median(d) * 2.5)
    for _ in range(4):
        c = np.linalg.lstsq(a[valid], borde[valid], rcond=None)[0]
        d = np.max(abs(borde - a @ c), axis=1)
        valid = d <= max(1.2, np.median(d) * 3.0)
    return c.astype(np.float32), x, y


def _dist(bgr):
    c, x, y = _modelo(bgr)
    h, w = bgr.shape[:2]
    d = np.zeros((h, w), np.float32)
    for ch in range(3):
        plano = cv2.extractChannel(bgr, ch)
        a, b, q, e, f, g = c[:, ch]
        col = b * x + f * x * x
        fil = a + q * y + g * y * y
        for i in range(0, h, 192):
            v = (
                fil[i : i + 192, None]
                + col[None, :]
                + (e * y[i : i + 192, None]) * x[None, :]
            )
            fondo = np.clip(np.rint(v), 0, 255).astype(np.uint8)
            err = cv2.subtract(cv2.LUT(plano[i : i + 192], _LIN), cv2.LUT(fondo, _LIN))
            cv2.accumulateSquare(err, d[i : i + 192])
    cv2.sqrt(d, d)
    return d


def _exterior(d, limit, tasa=0.50, radio=1, seguro=8.0):
    # En una mezcla de dos colores el punto medio de la diferencia de
    # luz lineal ofrece una primera aproximación al borde de la silueta.
    k = 2 * radio + 1
    vec = np.ones((k, k), np.uint8)
    salida = np.empty(d.shape, np.uint8)
    for y in range(0, len(d), 128):
        inicio = max(y - radio, 0)
        final = min(y + 128, len(d))
        fila = slice(y - inicio, final - inicio)
        franja = d[inicio : final + radio]
        alto = cv2.dilate(franja, vec)[fila]
        bajo = cv2.erode(franja, vec)[fila]
        masa = d[y:final] >= tasa * alto
        salida[y:final] = (alto >= limit) & (masa | (bajo >= seguro))
    return salida


def _histeresis(d, radio, base, umbral):
    m = _exterior(d, base, 0.5, radio, base)
    n, lab = cv2.connectedComponentsWithAlgorithm(m, 8, cv2.CV_32S, cv2.CCL_SAUF)
    tabla = np.zeros(n, np.uint8)
    # Un núcleo contrastado basta para confirmar un fragmento de trazo débil.
    tabla[lab[d > umbral]] = 1
    tabla[0] = 0
    return tabla[lab]


def _paleta(bgr, m):
    # Muestreo regular de colores exactos repetidos sobre el primer plano.
    clave = cv2.extractChannel(bgr, 0).astype(np.uint32)
    clave <<= 8
    clave += bgr[:, :, 1]
    clave <<= 8
    clave += bgr[:, :, 2]
    tot = int(np.count_nonzero(m))
    ancho = max(1, int(np.sqrt(tot / 450000)))
    z = clave[::ancho, ::ancho][m[::ancho, ::ancho] > 0]
    k, c = np.unique(z, return_counts=True)
    orden = np.argsort(-c, kind="stable")[:190]
    orden = orden[c[orden] > max(4.0, len(z) * 0.00006)]
    colores = k[orden]
    if len(colores) < 2:
        return m, None
    tabla = np.zeros(1 << 24, np.uint8)
    tabla[colores] = np.arange(1, len(colores) + 1, dtype=np.uint8)
    ids = tabla[clave] * m
    return ids, colores


def _contactos(ids, l, rad):
    a = np.zeros((l, l))
    for e in [ids, ids.T]:
        x = e[::2, :-rad:2]
        y = e[::2, rad::2]
        mask = (x != y) & (x > 0) & (y > 0)
        clave = x[mask].astype(np.int32) * l + y[mask]
        a += np.bincount(clave, minlength=l * l).reshape(l, l)
    return a + a.T


def _mcl(a, exp):
    # Van Dongen, Graph Clustering via a Discrete Uncoupling Process.
    # https://doi.org/10.1137/040608635
    # Normalización por columnas y autocontacto del tamaño del vecino más fuerte.
    a = a.copy()
    np.fill_diagonal(a, np.maximum(1, a.max(axis=0)))
    a /= a.sum(axis=0)
    for i in range(24):
        a = (a @ a) ** exp
        a /= a.sum(axis=0)
        if np.min(a.max(axis=0)) > 0.99999:
            break
    return np.argmax(a, axis=0).astype(np.uint8)


def _rellenar(ids, m):
    d, z = cv2.distanceTransformWithLabels(
        np.uint8(ids == 0), cv2.DIST_L2, 5, labelType=cv2.DIST_LABEL_PIXEL
    )
    del d
    tabla = np.zeros(z.max() + 1, np.uint8)
    # Recuperar la identidad desde las propias semillas, sin asumir su orden.
    for i in range(0, len(ids), 192):
        a = ids[i : i + 192]
        s = a != 0
        tabla[z[i : i + 192][s]] = a[s]
    return tabla[z] * m


def _fusion(z, minimo):
    # Medir los contactos horizontales y verticales de cada comunidad. El
    # contacto con el soporte se computa aparte de los contactos internos.
    l = int(z.max()) + 1
    a = np.zeros((l, l), dtype=np.float64)
    for e in [z, z.T]:
        x = e[:-1]
        y = e[1:]
        mask = x != y
        clave = x[mask].astype(np.int32) * l + y[mask]
        a += np.bincount(clave, minlength=l * l).reshape(l, l)
    a = a + a.T
    cc = np.arange(l, dtype=np.uint8)
    for _ in range(l):
        inter = a[:, 1:].sum(axis=1)
        inter[0] = 0
        prop = a[:, 0] / np.maximum(1, inter + a[:, 0])
        prop[inter == 0] = 2.0
        sel = prop.argmin()
        if prop[sel] >= minimo:
            break
        par = np.argmax(a[sel, 1:]) + 1
        cc[cc == sel] = par
        a[par, :] += a[sel, :]
        a[:, par] = a[par, :]
        a[par, par] = 0
        a[sel, :] = 0
        a[:, sel] = 0
    return cc[z]


def _encajar(bgr, ids, m):
    # Las tintas mixtas se atribuyen al color sólido contiguo más próximo
    # en luz lineal. Una diagonal exige una ventaja de color adicional.
    k = _rellenar(ids, m)
    h, w = m.shape
    for inicio in range(0, h, 128):
        _ajustar_franja(bgr, ids, m, k, inicio, inicio + 128)
    return k


def _ajustar_franja(bgr, ids, m, k, inicio, fin):
    h, w = m.shape
    y, x = np.nonzero((ids[inicio:fin] == 0) & (m[inicio:fin] != 0))
    if not len(x):
        return
    y += inicio
    s = _LIN[bgr[y, x]]
    coste = np.full(len(x), np.inf, np.float32)
    destino = k[y, x]
    for j, i in [(0, -1), (0, 1), (-1, 0), (1, 0), (-1, -1), (-1, 1), (1, -1), (1, 1)]:
        yy, xx = np.clip(y + j, 0, h - 1), np.clip(x + i, 0, w - 1)
        c = ids[yy, xx]
        u = np.flatnonzero(c)
        d = s[u] - _LIN[bgr[yy[u], xx[u]]]
        dist = np.einsum("ij,ij->i", d, d)
        if i and j:
            dist = dist * 1.35 + 10.0
        z = dist < coste[u]
        coste[u[z]] = dist[z]
        destino[u[z]] = c[u[z]]
    k[y, x] = destino


def _componentes(m, ordenar=False):
    # Un propietario distinto para cada porción físicamente separada.
    from scipy.ndimage import find_objects

    res = np.zeros(m.shape, np.uint16)
    inicio = 0
    primeras = []
    for j, zona in enumerate(find_objects(m), 1):
        if zona is None:
            continue
        parte = np.uint8(m[zona] == j)
        n, et = cv2.connectedComponentsWithAlgorithm(parte, 4, cv2.CV_32S, cv2.CCL_SAUF)
        if inicio + n > 65536:
            raise OverflowError("Más de 65535 fragmentos")
        if ordenar:
            for k, (y, x) in enumerate(find_objects(et), 1):
                primero = x.start + int((et[y.start, x] == k).argmax())
                primeras.append(
                    (zona[0].start + y.start) * m.shape[1] + zona[1].start + primero
                )
        sel = parte != 0
        res[zona][sel] = et[sel] + inicio
        inicio += n - 1
    if ordenar and inicio:
        tabla = np.zeros(inicio + 1, np.uint16)
        tabla[np.argsort(primeras) + 1] = np.arange(1, inicio + 1, dtype=np.uint16)
        for i in range(0, len(m), 256):
            res[i : i + 256] = tabla[res[i : i + 256]]
    return res


def segmentar(bgr):
    """Devuelve etiquetas uint16 H×W, con 0 para el soporte."""
    if (
        not isinstance(bgr, np.ndarray)
        or bgr.ndim != 3
        or bgr.shape[2] != 3
        or bgr.dtype != np.uint8
        or not bgr.size
    ):
        raise ValueError("Se requiere una matriz BGR uint8 no vacía.")
    m = _histeresis(_dist(bgr), 1, 8.0, 80.0)
    ids, col = _paleta(bgr, m)
    if col is None:
        return _componentes(m)
    contactos = _contactos(ids, len(col) + 1, 4)
    k = _encajar(bgr, ids, m)
    z = _fusion(_mcl(contactos, 1.75)[k], 0.4)

    # Fracción del perímetro observable frente al fondo. Cuando dominan
    # los contactos entre objetos, una región puede tener poca exposición
    # al soporte y aun así ser un objeto. Para siluetas aisladas, exigir
    # mayor exposición evita separar decoración interna.
    def longitud(a):
        return sum(np.count_nonzero(v[:-1] != v[1:]) for v in (a, a.T))

    exterior = longitud(m) / max(longitud(z), 1)
    umbral = 0.50 + 0.16 * min(1.0, max(0.0, 8.0 * exterior - 6.0))
    return _componentes(_fusion(z, umbral))
