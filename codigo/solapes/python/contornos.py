"""Refinamiento local de piezas superpuestas en ilustraciones de tonos planos."""

import cv2
import numpy as np
import paneles
import segmentar


def lineal():
    sr = np.arange(256, dtype=np.float64) / 255
    return np.where(sr <= 0.04045, sr / 12.92, ((sr + 0.055) / 1.055) ** 2.4)


def fraccion(im, m, radio=1):
    # Se consideran los bordes entre el soporte y las formas, sin desplazar la silueta.
    kernel = np.array([[0, 1, 0], [1, 1, 1], [0, 1, 0]], np.uint8)
    z = (m == 2) & (cv2.dilate((m == 1).astype(np.uint8), kernel) > 0)
    y, x = np.nonzero(z)
    h, w = m.shape
    if len(y) > 1_500_000:
        return y[:0], x[:0], np.zeros(0), np.zeros(0)
    valid = (y >= radio) & (x >= radio) & (y + radio < h) & (x + radio < w)
    y, x = y[valid], x[valid]
    lin = lineal()
    c = lin[im[y, x]]
    mejor = np.full(len(x), 100.0)
    peso = np.ones(len(x))
    for dy, dx in [
        (-1, 0),
        (0, 1),
        (0, -1),
        (1, 0),
        (-1, -1),
        (1, -1),
        (1, 1),
        (-1, 1),
    ]:
        a = lin[im[y + dy, x + dx]]
        b = lin[im[y - dy, x - dx]]
        v = b - a
        d = c - a
        vv = np.einsum("ij,ij->i", v, v)
        t = np.einsum("ij,ij->i", d, v) / np.maximum(vv, 1e-12)
        r = np.max(abs(d - t[:, None] * v), axis=1)
        usar = (
            (m[y + dy, x + dx] == 1)
            & (m[y - dy, x - dx] == 2)
            & (vv > 0.011)
            & (t >= 0)
            & (t < 1)
            & (r < mejor)
        )
        mejor[usar] = r[usar]
        peso[usar] = t[usar]
    return y, x, peso, mejor


def ajustar(im, m, q, n, um=0.015):
    y, x, t, r = fraccion(im, m)
    z = m.copy()
    d = (r < um) & (t < 0.47) & (np.r_[n, 0][q[y, x]] < m.size * 0.00016)
    z[y[d], x[d]] = 1
    return z


def hijos(i, z):
    j = z[0, i, 2]
    while j != -1:
        yield j
        j = z[0, j, 0]


def tinta(q, rgb, n, m):
    c = np.bincount(q[m == 2], minlength=len(n) + 1)[:-1]
    soporte = n - c
    extenso = (c > q.size * 0.004) & (soporte > q.size * 0.012)
    if extenso.any():
        return int(np.argmin(np.where(extenso, rgb.sum(axis=1), 1024)))
    return int(np.argmax(np.minimum(c, soporte)))


def bandas(m, q, n, tinta, im, rgb):
    # Caras alargadas con una superficie estratificada visible a través de
    # aperturas. El espesor y la orientación se deducen por proyección.
    _num, ind, stats = cv2.connectedComponentsWithStatsWithAlgorithm(
        (m == 2).astype(np.uint8), 4, cv2.CV_32S, cv2.CCL_SAUF
    )[:3]
    for j in np.flatnonzero(
        (stats[:, 4] > m.size * 0.0004) & (stats[:, 4] < m.size * 0.25)
    ):
        if not j:
            continue
        x, y, w, h = map(int, stats[j, :4])
        if max(w, h) < 3 * min(w, h) or min(w, h) < 16:
            continue
        s = np.s_[y : y + h, x : x + w]
        dentro = ind[s] == j
        z = m[s]
        pal = q[s]
        if h > w:
            dentro, z, pal = dentro.T, z.T, pal.T
            h, w = w, h
        if dentro.mean() > 0.95:
            continue
        p = dentro.sum(axis=0)
        punta = np.flatnonzero(p[: w // 3] > h * 0.88)
        fin = np.flatnonzero(p[2 * w // 3 :] > h * 0.88)
        if not len(punta) or not len(fin):
            continue
        lo = int(punta[-1]) + 1
        hi = int(fin[0]) + 2 * w // 3
        if not 0.3 * h < lo < h * 1.7 or not 0.3 * h < w - hi < h * 1.7:
            continue
        ancho = ((pal == tinta) & dentro).sum(axis=0)
        iz = np.flatnonzero(ancho[lo : lo + h // 3] > 0.55 * h)
        de = np.flatnonzero(ancho[hi - h // 3 : hi] > 0.55 * h)
        if len(iz) and len(de):
            lo += int(iz[-1]) + 1
            hi += int(de[0]) - h // 3
        if hi <= lo:
            continue
        y1, x1 = np.nonzero(dentro[:, lo:hi])
        k = len(n) + 1
        conteo = np.bincount(y1 * k + pal[y1, x1 + lo], minlength=k * h).reshape(h, k)
        principal = np.argmax(conteo, axis=1)
        maximo = conteo.max(axis=1)
        # Una misma franja cromática reaparece con espesor constante
        # a lo largo de un intervalo a pesar de las oclusiones.
        um = (hi - lo) * 0.175
        bien = (maximo >= um) & (maximo > 0.85 * np.max(conteo, axis=0)[principal])
        cortes = np.flatnonzero(np.diff(np.r_[0, bien, 0]))
        for a, b in cortes.reshape(-1, 2):
            tonos = np.unique(principal[a:b])
            if len(tonos) < 3 or b - a < 0.16 * h or b - a > 0.74 * h:
                continue
            cuenta = conteo[a:b, tonos].sum(axis=0)
            tonos = tonos[
                (cuenta >= 0.84 * conteo[:, tonos].sum(axis=0))
                & (tonos != len(n))
                & (tonos != tinta)
            ]
            if len(tonos) < 3:
                continue
            activo = np.isin(pal[:, lo:hi], tonos) & dentro[:, lo:hi]
            # En intersecciones suavizadas, comparar cada píxel con el
            # pigmento modal de su fila y la tinta del contorno transversal.
            vecino = cv2.dilate(activo.astype(np.uint8), np.ones((1, 3), np.uint8))
            y2, x2 = np.nonzero(
                (vecino > 0)
                & ~activo
                & dentro[:, lo:hi]
                & np.isin(principal, tonos)[:, None]
            )
            perfil = (
                im[s] if im[s].shape[:2] == dentro.shape else im[s].transpose(1, 0, 2)
            )
            luz = lineal()
            f = luz[rgb[principal[y2]]]
            tinta_luz = luz[rgb[tinta]]
            c = luz[perfil[y2, x2 + lo, ::-1]]
            v = f - tinta_luz
            alfa = np.einsum("ij,ij->i", c - tinta_luz, v) / np.maximum(
                np.einsum("ij,ij->i", v, v), 1e-9
            )
            error = abs(c - tinta_luz - alfa[:, None] * v).max(axis=1)
            incluir = (alfa > 0.51) & (alfa < 1.2) & (error < 0.035)
            activo[y2[incluir], x2[incluir]] = True
            z[:, lo:hi][activo] = 3
            z[:, :lo][dentro[:, :lo]] = 4
            z[:, hi:][dentro[:, hi:]] = 5
            break
    return m


def radios(cs, z, i):
    # Transferir la proporción del filete de contornos completos solo cuando
    # la estructura concéntrica interior también coincide.
    area = cv2.contourArea(cs[i])
    relativo = np.sqrt(
        max((cv2.contourArea(cs[j]) for j in hijos(i, z)), default=0) / area
    )
    if relativo < 0.15:
        return None
    candidatos = []
    for j, c in enumerate(cs):
        _x, _y, w, h = cv2.boundingRect(c)
        if min(w, h) < 24 or abs(w - h) > 0.045 * w:
            continue
        r = cv2.contourArea(c)
        if not 0.72 * w * h < r < 0.83 * w * h:
            continue
        par = z[0, j, 3]
        if par < 0 or par == i:
            continue
        hueco = max((cv2.contourArea(cs[k]) for k in hijos(j, z)), default=0)
        if abs(np.sqrt(hueco / r) - relativo) > 0.014:
            continue
        _, _, pw, ph = cv2.boundingRect(cs[par])
        if not 1.03 * w < pw < 1.24 * w or abs(pw - ph) > 0.04 * pw:
            continue
        exterior = cv2.contourArea(cs[par])
        if not 0.72 * pw * ph < exterior < 0.83 * pw * ph:
            continue
        candidatos.append(
            (np.sqrt(exterior / np.pi) + 0.45) / (np.sqrt(r / np.pi) - 0.45)
        )
    if len(candidatos) < 2:
        return None
    mediana = np.median(candidatos)
    if np.median(abs(np.asarray(candidatos) - mediana)) > 0.004:
        return None
    return mediana * (np.sqrt(area / np.pi) - 0.45)


def arcos(m, q, t, cs, z):
    # Cuando dos filetes del mismo color se funden, una isla cerrada
    # en el interior ofrece una segunda medida del espesor exterior.
    n = int(m.max())
    for i, cnt in enumerate(cs):
        _x, _y, w, h = cv2.boundingRect(cnt)
        if min(w, h) < 16 or abs(w - h) > 0.055 * w or w * h < 0.00017 * m.size:
            continue
        parent = z[0, i, 3]
        if parent < 0 or z[0, i, 2] == -1:
            continue
        area = cv2.contourArea(cnt)
        if not 0.73 * w * h < area < 0.82 * w * h:
            continue
        r = parent
        depth = 0
        while r != -1:
            depth += 1
            r = z[0, r, 3]
        if depth % 2 == 0:
            continue
        # Exigir un exterior irregular compartido. Las piezas ya separadas
        # tienen su propio borde circular completo.
        _px, _py, pw, ph = cv2.boundingRect(cs[parent])
        if max(pw, ph) < 2.4 * w or pw * ph > 0.23 * m.size:
            continue
        if cv2.contourArea(cs[parent]) > 0.65 * pw * ph:
            continue
        if len(cnt) < 5:
            continue
        (cx, cy), (wa, ha), _ = cv2.fitEllipse(cnt)
        radio = (wa + ha) / 4
        if abs(wa - ha) > radio * 0.05:
            continue
        pad = int(np.ceil(radio * 1.27))
        if (
            cy < pad
            or cx < pad
            or cy + pad + 1 >= m.shape[0]
            or cx + pad + 1 >= m.shape[1]
        ):
            continue
        sy, sx = int(cy) - pad, int(cx) - pad
        s = np.s_[sy : sy + 2 * pad + 1, sx : sx + 2 * pad + 1]
        v = m[s]
        if np.mean(v == 2) < 0.10:
            continue
        ink = (q[s] == t).astype(np.uint8)
        u = np.arange(2 * pad + 1)
        rr = np.hypot((u + sy - cy)[:, None], u + sx - cx)
        borde = (
            (cv2.erode(ink, np.array([[0, 1, 0], [1, 1, 1], [0, 1, 0]], np.uint8)) == 0)
            & (ink != 0)
            & (rr > radio * 1.04)
            & (rr < radio * 1.22)
        )
        perfil = np.bincount(np.round(rr[borde]).astype(int), minlength=pad + 1)
        mejor = np.argmax(np.convolve(perfil, [1, 2, 1], "same"))
        if not mejor:
            continue
        arista = borde & (abs(rr - mejor) < 1.25)
        if np.count_nonzero(arista) < 1.1 * radio:
            continue
        fuera = np.median(rr[arista]) + 0.46
        previsto = radios(cs, z, i)
        if (
            previsto is not None
            and abs(previsto - fuera) > 0.8
            and 1.04 * radio < previsto < 1.22 * radio
        ):
            fuera = previsto
        z1 = rr < fuera
        sure = rr < fuera - 1.2
        c = z1 & ((ink > 0) | sure)
        if (v[sure] > 5).mean() > 0.90:
            continue
        n += 1
        v[c] = n
    return m


def trazos(m, q, t, cs, z):
    # Busca superficies delineadas en las que el filete se une al sombreado
    # o a otro contorno de la misma tinta. El espesor se mide en la imagen.
    maxid = int(m.max())
    for i, cnt in enumerate(cs):
        area = cv2.contourArea(cnt)
        if area < m.size * 0.001 or area > m.size * 0.12:
            continue
        x, y, w, h = cv2.boundingRect(cnt)
        if area > 0.58 * w * h or cv2.arcLength(cnt, True) ** 2 < 22 * area:
            continue
        parent = z[0, i, 3]
        if parent == -1:
            continue
        ext = cs[parent]
        e = cv2.contourArea(ext)
        if e > m.size * 0.16 or area / e < 0.1:
            continue
        par = parent
        depth = 0
        while par != -1:
            depth += 1
            par = z[0, par, 3]
        if not depth % 2:
            continue
        x, y, w, h = cv2.boundingRect(ext)
        if x == 0 or y == 0 or x + w == m.shape[1] or y + h == m.shape[0]:
            continue
        x -= 1
        y -= 1
        w += 2
        h += 2
        s = np.s_[y : y + h, x : x + w]
        dentro = np.zeros((h, w), np.uint8)
        cv2.drawContours(dentro, [cnt], 0, 1, -1, offset=(-x, -y))
        mascara = np.zeros((h, w), np.uint8)
        cv2.drawContours(mascara, [ext], 0, 1, -1, offset=(-x, -y))
        borde = np.zeros((h, w), np.uint8)
        cv2.drawContours(borde, [cnt], 0, 1, 1, offset=(-x, -y))
        r = cv2.distanceTransform(mascara, cv2.DIST_L2, cv2.DIST_MASK_PRECISE)
        d = cv2.distanceTransform(1 - dentro, cv2.DIST_L2, cv2.DIST_MASK_PRECISE)
        ancho = np.median(r[borde != 0])
        if ancho < 1 or ancho > min(h, w) * 0.15:
            continue
        candidato = (mascara != 0) & (
            (dentro != 0) | ((d <= 2.25 * ancho) & (q[s] == t))
        )
        zona = m[s]
        activo = (zona == 2) & candidato
        if activo.sum() < area * 0.2:
            continue
        maxid += 1
        zona[activo] = maxid
    return m


def intercalar(m, q, rgb, n):
    cuenta = np.bincount(q[m == 1], minlength=len(n) + 1)[:-1]
    # Algunos colores del soporte también aparecen en otras superficies
    # grandes. Se conserva la continuidad únicamente en islas delgadas.
    ancla = (cuenta > 0.985 * n) & (cuenta > 0.025 * q.size)
    if not np.any(ancla):
        return m
    distancia = np.min(np.max(abs(rgb[:, None] - rgb[ancla]), axis=2), axis=1)
    posible = (distancia <= 4) & (n > m.size * 0.002) & ~ancla
    posible[tinta(q, rgb, n, m)] = False
    nuevo = m.copy()
    if posible.any():
        cercano = np.r_[posible, False][q] & (m == 2)
        interior = cv2.erode(cercano.astype(np.uint8), np.ones((3, 3), np.uint8))
        exterior = cv2.dilate((m == 1).astype(np.uint8), np.ones((3, 3), np.uint8))
        nuevo[
            cercano
            & (exterior > 0)
            & (cv2.dilate(interior, np.ones((5, 5), np.uint8)) == 0)
        ] = 1
    return nuevo


def reparar(b, q, t):
    # Recuperar las islas de sombra unidas al trazo principal de una
    # superficie. No tocar los contornos repetidos de elementos alargados.
    _, i, s = paneles.grupos(b > 1)
    w, h = s[:, 2:4].astype(float).T
    ancho = np.maximum(w, h) > 3 * np.minimum(w, h)
    u = (q == t) & (b == 2) & ~ancho[i]
    b[u] = 1
    return b


def continuidad(m, q, n):
    # Un perfil cerrado de poca área puede ser extenso en los dos ejes.
    # Comprobar si su propio pigmento reaparece en el primer plano.
    original = np.bincount(q[m == 2], minlength=len(n) + 1)[:-1]
    mixtos = np.flatnonzero((original > 0.75 * n) & (n - original > 0.0008 * m.size))
    for tono in mixtos:
        _, lab, st = paneles.grupos((m == 1) & (q == tono))
        _x, _y, w, h, a = st.T
        perfil = (w > 0.2 * m.shape[1]) & (h > 0.2 * m.shape[0]) & (a < 0.16 * w * h)
        perfil[0] = False
        for j in np.flatnonzero(perfil):
            pieza = lab == j
            anillo = cv2.dilate(pieza.astype(np.uint8), np.ones((3, 3), np.uint8))
            comunes = (anillo != 0) & ~pieza
            if (m[comunes] == 2).mean() > 0.6:
                m[pieza] = 2
    return m


def subpiezas(m, q, rgb, n, im):
    m = continuidad(m, q, n)
    i = tinta(q, rgb, n, m)
    g = (q == i).astype(np.uint8)
    cs, z = cv2.findContours(g, cv2.RETR_TREE, cv2.CHAIN_APPROX_SIMPLE)
    if z is None or len(cs) > 12000:
        return m
    dest = intercalar(m, q, rgb, n).astype(np.uint16)
    cuenta = np.bincount(q[m == 1], minlength=len(n) + 1)[:-1]
    ampliar = (cuenta > 0.995 * n) & (cuenta > 0.06 * q.size)
    dest[(m == 2) & np.r_[ampliar, False][q]] = 1
    dest = bandas(dest, q, n, i, im, rgb)
    obj = 5
    orden = sorted(range(len(cs)), key=lambda i: -cv2.contourArea(cs[i]))
    for i in orden:
        cnt = cs[i]
        _x, _y, w, h = cv2.boundingRect(cnt)
        area = cv2.contourArea(cnt)
        if area < max(45, m.size * 0.0001):
            break
        if w * h > 0.08 * m.size or min(w, h) < 10 or area / (w * h) < 0.6:
            continue
        if z[0, i, 2] == -1 or min(w, h) < 0.94 * max(w, h):
            continue
        par = z[0, i, 3]
        depth = 0
        while par != -1:
            depth += 1
            par = z[0, par, 3]
        if depth % 2:
            continue
        parent = z[0, i, 3]
        if parent >= 0:
            _xx, _yy, ww, hh = cv2.boundingRect(cs[parent])
            if ww < 3 * w and hh < 3 * h and abs(ww - hh) > 0.36 * max(ww, hh):
                continue
            if ww < 3 * w and hh < 3 * h and abs(ww - hh) < 0.08 * max(ww, hh):
                continue
        # Requiere pigmento limítrofe, interior detallado y soporte distinto.
        u = cnt[:, 0, :]
        if np.mean(np.isin(dest[u[:, 1], u[:, 0]], (2, 4, 5))) < 0.95:
            continue
        if parent >= 0 and min(ww, hh) < 2 * w:
            # En el interior de una cara estrecha, aislar un elemento
            # concéntrico sólo si se puede resolver su aro exterior.
            hueco = max((cv2.contourArea(cs[k]) for k in hijos(i, z)), default=0)
            espesor = (np.sqrt(area) - np.sqrt(hueco)) / np.sqrt(np.pi)
            if espesor < (8.0 if max(ww, hh) > 4 * min(ww, hh) else 4.0):
                continue
        # asegurarse que no es una cara rectangular ya definida por la silueta
        per = cv2.arcLength(cnt, True)
        if 4 * np.pi * area < 0.78 * per * per:
            continue
        obj += 1
        cv2.drawContours(dest, cs, i, obj, -1)
    t = tinta(q, rgb, n, m)
    dest = arcos(dest, q, t, cs, z)
    if obj == 5:
        return dest
    return reparar(trazos(dest, q, t, cs, z), q, t)


def separar(im, m, q, rgb, n):
    """Partición a resolución de entrada. Solo se usan los colores observados."""
    if len(n) < 4 or min(m.shape) < 16 or not np.any(m == 2):
        return segmentar.separar(m)
    bordes = ajustar(im, m, q, n)
    piezas = subpiezas(bordes, q, rgb, n, im)
    if piezas.max() <= 5:
        return segmentar.separar(piezas)
    # No volver a barrer todo el lienzo por cada contorno individual.
    # Las superficies comunes sí se separan en componentes de 4 vecinos.
    aparte = piezas > 5
    comunes = piezas.copy()
    comunes[aparte] = 6
    mapa = segmentar.separar(comunes)
    ultimo = int(mapa.max())
    if ultimo + int(piezas.max()) - 5 > 65535:
        return piezas.astype(np.uint16)
    mapa[aparte] = piezas[aparte] - 5 + ultimo
    return mapa
