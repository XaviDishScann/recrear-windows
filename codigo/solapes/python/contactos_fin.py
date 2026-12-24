"""Reagrupación de pigmentos en ilustraciones con numerosas superficies planas."""

import math

import cv2
import numpy as np
import paneles


def mezclas(rgb, n, a, tabla, size):
    """Proyectar tonos débiles sobre pares vecinos en luz lineal.

    Exigir contacto con los dos extremos distingue una transición
    antialias de un pigmento real próximo a la misma recta de mezcla.
    """
    tono = rgb.astype(np.float64) / 255
    tono = np.where(tono <= 0.04045, tono / 12.92, ((tono + 0.055) / 1.055) ** 2.4)
    anclas = np.where(n >= 0.004 * size)[0][:32]
    if len(anclas) < 2:
        return
    origen, destino = np.triu_indices(len(anclas), 1)
    i, j = anclas[origen], anclas[destino]
    eje = tono[j] - tono[i]
    longitud = (eje**2).sum(axis=1)
    for u in np.flatnonzero(n < 0.004 * size):
        delta = tono[u] - tono[i]
        t = (delta * eje).sum(axis=1) / longitud
        residuo = np.linalg.norm(delta - t[:, None] * eje, axis=1)
        bueno = (residuo < 0.005) & (t > 0.05) & (t < 0.95) & (longitud > 0.05)
        if not bueno.any():
            continue
        votos = (a[u, i] + 1) * (a[u, j] + 1) * bueno
        k = np.argmax(votos)
        if votos[k] >= 5 and a[u, i[k]] and a[u, j[k]]:
            tabla[u] = tabla[i[k] if t[k] < 0.5 else j[k]]


def filetes(z):
    # Anchura característica de las líneas largas en la tinta principal.
    tinta = (z == 2).astype(np.uint8)
    _, comp, stats = paneles.grupos(tinta)
    _, _, w, h, area = stats.T
    fino = (area < 0.10 * w * h) & (w > z.shape[1] * 0.05) & (h > z.shape[0] * 0.05)
    fino[0] = False
    if fino.sum() < 2:
        return None
    dentro = tinta & (cv2.erode(tinta, np.ones((3, 3), np.uint8)) == 0)
    borde = np.bincount(comp[dentro > 0], minlength=len(w))
    return float(np.median(math.sqrt(2) * area[fino] / np.maximum(1, borde[fino])))


def medir(q, alpha, k0, k1, ancho):
    # Muestras de perfil en ambas direcciones. Corregir la inclinación
    # midiendo la pendiente del baricentro de tres secciones contiguas.
    medidas = []
    for p, r in [(q, alpha), (q.T, alpha.T)]:
        y, x = np.where((p[:, :-1] == k1) & (p[:, 1:] == k0))
        if len(y) > 500000:
            return None
        w = p.shape[1]
        sub = p[y[:, None], np.minimum(x[:, None] + np.arange(1, 9), w - 1)]
        ok = (sub == k0).cumprod(1).sum(1)
        z = (
            (ok < 6)
            & (sub[np.arange(len(y)), np.minimum(ok, 7)] == k1)
            & (x >= 5)
            & (x <= w - 10)
            & (y >= 2)
            & (y < p.shape[0] - 2)
        )
        y, x = y[z], x[z]
        occ = r[
            y[:, None, None] + np.arange(-1, 2)[None, :, None],
            x[:, None, None] + np.arange(-2, 9)[None, None, :],
        ]
        tot = occ.sum(2)
        pos = (occ * np.arange(-2, 9)[None, None, :]).sum(2) / np.maximum(tot, 0.001)
        slope = 0.5 * (pos[:, 2] - pos[:, 0])
        medidas.append(tot[:, 1] / np.hypot(1, slope))
    anchos = np.concatenate(medidas)
    if len(anchos) < 100:
        return None
    hist, _ = np.histogram(anchos, np.arange(0.025, 5.0, 0.05))
    votos = np.convolve(hist, [1, 2, 3, 4, 3, 2, 1], mode="same")
    picos = np.flatnonzero(
        (votos >= max(230, 0.02 * votos.max()))
        & (votos >= np.roll(votos, 1))
        & (votos >= np.roll(votos, -1))
    )
    if not picos.size:
        return None
    for pico in picos[::-1]:
        centro = (pico + 1) * 0.05
        if not 1.2 < centro < 4.0 or abs(centro - ancho) > 0.20 * ancho:
            continue
        muestra = anchos[abs(anchos - centro) < 0.16]
        if len(muestra) < 100 or (abs(muestra - centro) < 0.08).mean() < 0.62:
            continue
        return float(np.median(muestra))
    # Si predomina un borde más estrecho, buscar un modo menor
    # compatible con las medidas de los filetes de la misma lámina.
    cercanos = anchos[abs(anchos - ancho) < 0.12 * ancho]
    if len(cercanos) >= 40:
        valor = float(np.median(cercanos))
        if np.median(abs(cercanos - valor)) < 0.08:
            return valor
    return None


def soporte(im, q, rgb, k0, k1, z):
    # Recuperar la anchura del trazo en zonas donde entra en contacto
    # con la siguiente tinta por ambos lados. Fuera de ellas el contorno
    # puede confundirse con el plano si los dos tienen el mismo tono.
    core = (q == k0).astype(np.uint8)
    ramp = (q == k1).astype(np.uint8)
    vecinos = np.ones((3, 3), np.uint8)
    a, b = np.where(
        (core & cv2.dilate(ramp, vecinos)) | (ramp & cv2.dilate(core, vecinos))
    )
    if len(a) < 200 or len(a) > 500000:
        return
    t = np.arange(256) / 255.0
    t = np.where(t <= 0.04045, t / 12.92, ((t + 0.055) / 1.055) ** 2.4)
    origen = t[rgb[k0, ::-1]]
    eje = t[rgb[k1, ::-1]] - origen
    alpha = core.astype(np.float32)
    f = ((t[im[a, b]] - origen) * eje).sum(1) / np.dot(eje, eje)
    alpha[a, b] = 1 - np.clip(f, 0, 1)
    ancho = filetes(z)
    if ancho is None:
        return
    radio = medir(q, alpha, k0, k1, ancho)
    if radio is None:
        return
    alpha[:] = ramp
    alpha[a, b] = np.clip(f, 0, 1)
    core = cv2.morphologyEx(core, cv2.MORPH_CLOSE, np.ones((5, 5), np.uint8))
    core[(ramp != 0) | (z != 0)] = 0
    # Para un semiplano con frontera recta, la integral de la gaussiana
    # equivale a una distancia firmada. Así se evita redondear el radio.
    sigma = 1.5
    corte = math.erfc(radio / (math.sqrt(2 * sigma * sigma + 1 / 6))) * 0.5
    core[cv2.GaussianBlur(alpha, (17, 17), sigma) >= corte] = 0
    _, r, st = paneles.grupos(core)
    p = st[:, 4] > q.size * 0.001
    p[0] = False
    z[p[r]] = 3


def discontinuas(im, z, rgb, base):
    # Extremos de trazos interrumpidos con periodo estable.
    paper = rgb[base, ::-1]
    t = np.arange(256) / 255
    t = np.where(t <= 0.04045, t / 12.92, ((t + 0.055) / 1.055) ** 2.4)
    for imagen, cl in ((im, z), (im.transpose(1, 0, 2), z.T)):
        blanco = cl == 1
        h, w = blanco.shape
        fuerte = np.flatnonzero((blanco[:, 1:] & ~blanco[:, :-1]).sum(1) > 20)
        for y in fuerte:
            mask = blanco[y]
            ini = np.flatnonzero(np.diff(np.r_[0, mask, 0]) == 1)
            fin = np.flatnonzero(np.diff(np.r_[0, mask, 0]) == -1)
            largo = fin - ini
            usar = (largo > 3) & (largo < 90) & (ini > 3) & (fin < w - 4)
            if usar.sum() < 16:
                continue
            i, f = ini[usar], fin[usar]
            d = np.diff(i)
            dif = np.bincount(d)
            s = np.convolve(dif, np.ones(3), mode="same")
            k = int(np.argmax(s))
            if s[k] < max(16, 0.45 * len(d)) or k < 7:
                continue
            tramo = np.flatnonzero(abs(d - k) <= 1)
            a, b = i[tramo.min()], f[tramo.max() + 1]
            if (
                min(y, h - y) < 8
                or blanco[y - 6, a:b].mean() > 0.2
                or blanco[y + 6, a:b].mean() > 0.2
            ):
                continue
            hueco = np.flatnonzero(
                np.r_[False, mask[:-1]] & np.r_[mask[1:], False] & ~mask
            )
            hueco = hueco[(hueco >= a) & (hueco < b)]
            for name, lado in ((i, -1), (f - 1, 1)):
                x = name[(name >= a) & (name < b)] + lado
                vecino = imagen[y, x + lado]
                eje = t[paper] - t[vecino]
                frac = ((t[imagen[y, x]] - t[vecino]) * eje).sum(1) / np.maximum(
                    0.001, (eje * eje).sum(1)
                )
                cl[y, x[(frac > 0.40) & (frac < 0.49)]] = 1
            cl[y, hueco] = 1


def mejorar(im, m, corregida=None):
    """Refinar la partición de ilustraciones con tinta y soportes planos.

    Si la escena carece de pigmentos principales suficientes, conservar
    el mapa inicial. La imagen corregida opcional evita repetir núcleos.
    """
    if corregida is None:
        corregida = paneles.corregida(im)
    datos = paneles.paleta(corregida)
    if datos is None:
        return m
    q, rgb, n, a, _ = datos
    base = paneles.papel(*datos)
    d = np.max(abs(rgb - rgb[base]), axis=1)
    fondo = d <= 18
    trans = a[:-1, :-1][:, fondo].sum(axis=1)
    tinta = (trans >= max(20.0, np.sqrt(q.size) * 0.5)) & (trans / n > 0.02) & (d >= 80)
    if len(n) < 8 or n[4] < q.size * 0.008 or not tinta.any():
        return m
    tinta &= (trans > np.sqrt(q.size) * 2) | (n < q.size * 0.002)
    candidato = ~fondo & ~tinta
    if np.count_nonzero(candidato & (n >= q.size * 0.005)) < 2:
        return m
    otra = int(np.argmax(n * candidato))
    tabla = np.r_[fondo.astype(np.uint8) + 2 * tinta.astype(np.uint8), np.uint8(0)]
    vecino = np.argmax(a[otra, :-1] * (~fondo & ~tinta & (n >= q.size * 0.005)))
    if (
        vecino != otra
        and a[otra, vecino] > 0
        and abs(rgb[vecino] - rgb[otra]).max() > 32
    ):
        tabla[otra] = 3
    mezclas(rgb, n, a, tabla, q.size)
    z = tabla[q]
    if tabla[otra] == 0 and vecino != otra and a[otra, vecino] > 200:
        soporte(im, q, rgb, otra, vecino, z)
    directo = tabla[otra] == 3
    if directo:
        discontinuas(im, z, rgb, base)
    reg, c, stats, i, j, apoyo, per = paneles.relaciones(z)
    x, y, w, h, area = stats.T
    if len(c) > 65536:
        return m
    p = np.arange(len(c))
    vecinos = c[j] == 2
    contacto = np.bincount(i, weights=apoyo * vecinos, minlength=len(c))
    rectangulo = (area > 0.45 * w * h) & (area > 50) & (area < reg.size * 0.02)
    interior = (
        (x[i] >= x[j] - 1)
        & (y[i] >= y[j] - 1)
        & (x[i] + w[i] <= x[j] + w[j] + 1)
        & (y[i] + h[i] <= y[j] + h[j] + 1)
    )
    absorbe = (
        (c[i] == 0)
        & (area[i] > 16)
        & (area[i] > 0.15 * area[j])
        & (contacto[i] > 0.5 * per[i])
        & (apoyo > 0.08 * per[i])
    )
    ady = np.bincount(i, weights=apoyo * ((c[j] == 0) | (c[j] == 3)), minlength=len(c))
    hueco = (
        (c[i] != 2)
        & rectangulo[j]
        & (area[i] < 0.2 * area[j])
        & (ady[j] > 0.01 * per[j])
    )
    # Detectar placas que tocan filetes del mismo pigmento.
    margen = np.minimum(60, np.maximum(3, np.maximum(w, h)))
    izq = np.maximum(0, x - margen)
    der = np.minimum(z.shape[1], x + w + margen)
    sup = np.maximum(0, y - margen)
    inf = np.minimum(z.shape[0], y + h + margen)
    integral = cv2.integral((z == 2).astype(np.uint8))
    tierra = (integral[inf, der] - integral[inf, izq]) - (
        integral[sup, der] - integral[sup, izq]
    )
    densidad = tierra / np.maximum(1, (der - izq) * (inf - sup))
    cerca = (
        (densidad[i] > 0.60)
        & (area[j] > 0.001 * q.size)
        & (apoyo > 0.45 * per[i])
        & (area[j] > area[i] * 10)
        & (area[j] < 0.02 * q.size)
    )
    hueco |= cerca
    cand = np.flatnonzero(
        vecinos
        & (
            (
                absorbe
                & (w[j] > 0.40 * w[i])
                & (h[j] > 0.20 * h[i])
                & (area[j] < area[i])
            )
            | (interior & hueco)
        )
    )
    for k in cand[np.argsort(apoyo[cand], kind="stable")]:
        p[i[k]] = j[k]
    j2 = (
        (p[i] != i)
        & (c[i] == 0)
        & vecinos
        & (area[i] > 300)
        & (area[i] > area[j])
        & (apoyo > 0.125 * per[j])
        & ((h[j] > 0.36 * h[i]) | (w[j] > 0.36 * w[i]))
    )
    p[j[j2]] = p[i[j2]]
    p = p[p]
    # Incluir las contraformas de glifos dentro de una placa opaca.
    k = (
        (p[j] != j)
        & (c[j] == 1)
        & (c[i] == 2)
        & (area[i] < area[j])
        & (~rectangulo[i])
        & interior
    )
    p[i[k]] = p[j[k]]
    k = (
        (p[j] != j)
        & (c[j] == 1)
        & (c[i] == 2)
        & (area[i] < area[j])
        & interior
        & (apoyo == per[i])
    )
    p[i[k]] = p[j[k]]
    if not directo:
        return p.astype(np.uint16)[reg]
    # Coherencia local de cartelas y detalles de un mismo trazo.
    op = (z != 1).astype(np.uint8)
    _, isl, ss = paneles.grupos(op)
    nw, nh, na = ss[:, 2], ss[:, 3], ss[:, 4]
    candidatos = (na <= 0.009 * q.size) & (na > 0.50 * nw * nh)
    candidatos[0] = False
    if candidatos.any():
        a = isl.ravel()
        muestra = np.flatnonzero(candidatos[a])
        en = a[muestra]
        ides = reg.ravel()[muestra]
        unir = np.zeros(len(ss), int)
        unir[en] = p[ides]
        p[ides] = unir[en]
    # Rótulos en negativo y glifos encerrados.
    acotados = (
        (c[i] == 2)
        & (c[j] == 1)
        & interior
        & (area[j] < 0.001 * q.size)
        & (area[i] < 0.30 * area[j])
        & (area[j] > 0.00004 * q.size)
        & (area[j] > 0.35 * w[j] * h[j])
        & (apoyo > per[i] * 0.70)
    )
    p[i[acotados]] = p[j[acotados]]
    return p.astype(np.uint16)[reg]
