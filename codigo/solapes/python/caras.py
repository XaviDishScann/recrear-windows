"""Clasificación de caras por alcance conexo y mezcla de tonos del soporte."""

import numpy as np
import paneles


def distancia(tonos, anclas):
    """Distancia al segmento RGB más próximo formado por dos tonos de referencia."""
    minimos = np.full(len(tonos), np.inf)
    for a in anclas:
        for b in anclas:
            v = (b - a).astype(np.float64)
            z = np.clip((tonos - a) @ v / max(1.0, v @ v), 0.0, 1.0)
            dif = np.abs(tonos - a - z[:, None] * v)
            minimos = np.minimum(minimos, dif.max(axis=1))
    return minimos


def caras(im, *, datos=None):
    if datos is None:
        datos = paneles.paleta(paneles.corregida(im))
    if datos is None:
        return
    q, rgb, n, _, marco = datos
    borde = int(np.argmax(marco))
    if borde == len(n) or marco[borde] < marco.sum() * 0.65:
        return
    area = n / q.size
    seleccion = np.flatnonzero(area > 0.003)
    if (
        not len(seleccion)
        or np.max(area[seleccion[seleccion != borde]], initial=0) < 0.08
    ):
        return
    h, w = q.shape
    largo = np.zeros(len(n), bool)
    dispersion = np.zeros(len(n))
    fraccion = np.zeros(len(n))
    maximo = np.zeros(len(n))
    base = np.zeros(q.shape, bool)
    aisladas = np.zeros_like(base)
    exterior = np.zeros_like(base)
    for i in seleccion:
        _, lab, stats = paneles.grupos(q == i)
        geometria = stats[1:, 2:4] / [w, h]
        pesos = stats[1:, 4] / n[i]
        if i == borde:
            ids = np.unique(np.concatenate((lab[0], lab[-1], lab[:, 0], lab[:, -1])))
            exterior = np.isin(lab, ids[ids > 0])
            del lab
            continue
        anchura = geometria.max(axis=1)
        extensas = (anchura > 0.60) & (pesos > 0.006)
        largo[i] = extensas.any()
        dispersion[i] = 1 / (pesos @ pesos)
        fraccion[i] = pesos[extensas].sum()
        maximo[i] = np.max(anchura)
        if largo[i]:
            base[np.r_[False, extensas][lab]] = True
            # Una cara compacta de escala intermedia puede compartir el tono
            # de otra más extensa. Mantener su independencia espacial.
            ocupacion = stats[1:, 4] / np.prod(
                stats[1:, 2:4].astype(np.float64), axis=1
            )
            compactas = (
                (anchura > 0.18) & ~extensas & (pesos > 0.02) & (ocupacion > 0.40)
            )
            aisladas |= np.r_[False, compactas][lab]
        del lab
    semillas = largo & (area > 0.035)
    if semillas.sum() < 2:
        return
    residuo = distancia(rgb, rgb[semillas])
    difuso = (dispersion > 3) & (residuo < 3.5) & (area > 0.003) & ~largo
    ramas = (fraccion > 0) & (maximo < 0.9) & (residuo < 3.5)
    unidos = difuso | ramas
    unidos[borde] = False
    base[np.r_[unidos, False][q] & ~aisladas] = True
    # El contorno de una cara puede emplear el mismo pigmento que un relieve
    # aislado. Propagar una sola vez según la fracción de contacto de cada isla.
    agregar = np.zeros_like(base)
    for i in np.flatnonzero(semillas & ~unidos & (fraccion < 0.995)):
        cant, comp, _ = paneles.grupos((q == i) & ~base)
        apoyo = np.zeros(cant, np.int64)
        total = np.zeros(cant, np.int64)
        for cc, bb in ((comp, base), (comp.T, base.T)):
            d = cc[:-1] != cc[1:]
            for lab, otro in ((cc[:-1], bb[1:]), (cc[1:], bb[:-1])):
                t = lab[d]
                total += np.bincount(t, minlength=cant)
                apoyo += np.bincount(t[otro[d]], minlength=cant)
        incluir = 3 * apoyo > 2 * total
        incluir[0] = False
        agregar |= incluir[comp]
        del comp
    base |= agregar
    m = np.where(exterior, 0, np.where(base, 1, 2)).astype(np.uint8)
    return m


def depurar(m, escala=2):
    if escala == 0:
        return m
    reg, c, stats, i, j, n, per = paneles.relaciones(m)
    esp = max(1, min(m.shape) * escala / 1000)
    tam = stats[:, 4]
    t0 = np.bincount(i, weights=n * (c[j] == 0), minlength=len(c))
    t1 = np.bincount(i, weights=n * (c[j] == 1), minlength=len(c))
    final = c.astype(np.uint8)
    fina = (c == 2) & ((tam * 2 < esp * per) | (tam < 4 * esp * esp))
    final[fina] = t1[fina] >= t0[fina]
    hueco = (c == 1) & (t0 == 0) & ((tam < 4 * esp * esp) | (tam * 4 < esp * per))
    final[hueco] = 2
    return final[reg]
