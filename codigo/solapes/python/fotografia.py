"""Fotos opacas. Grafo de regiones y ajuste local con energía de Potts.

Las aristas son parejas axiales entre posiciones de la imagen. Para
fusionar regiones cuenta el contraste medio a cinco escalas de toda su
frontera compartida. El ajuste final siempre utiliza la cuadrícula nativa.
"""

import heapq

import cv2
import numpy as np
import segmentar


def respaldos(im):
    t = im.astype(np.float32)
    out = []
    for s in (0, 0.85, 1.65, 3.4, 5.5):
        k = t if s == 0 else cv2.GaussianBlur(t, (0, 0), s)
        out.append(
            [
                np.linalg.norm(np.diff(k, axis=ax), axis=2) * max(1, s * 1.9)
                for ax in (0, 1)
            ]
        )
    return np.mean(np.stack([u[0] for u in out]), axis=0), np.mean(
        np.stack([u[1] for u in out]), axis=0
    )


def fundir(m, gradientes):
    h, w = m.shape
    t = int(m.max()) + 1
    area = np.bincount(m.flat, minlength=t)
    ar = []
    v = []
    for (a, b), campo in zip(((m[:-1], m[1:]), (m[:, :-1], m[:, 1:])), gradientes):
        d = a != b
        x = a[d].astype(np.int64)
        y = b[d].astype(np.int64)
        ar.append(np.minimum(x, y) * t + np.maximum(x, y))
        v.append(campo[d])
    claves, dist, cnt = np.unique(
        np.concatenate(ar), return_inverse=True, return_counts=True
    )
    pesos = np.bincount(dist, weights=np.concatenate(v)) / np.maximum(1, cnt)
    limite = int(12 * np.sqrt(h * w))
    padres = np.arange(t)
    grafo = [{} for _ in range(t)]
    cola = []

    def insertar(i, j, n, p):
        grafo[i][j] = grafo[j][i] = (n, p)
        heapq.heappush(cola, (p * (1 + min(area[i], area[j]) ** 0.33 * 0.32), i, j, n))

    for p, l, n in zip(pesos, claves, cnt):
        insertar(int(l // t), int(l % t), int(n), float(p))
    total = cnt.sum()

    def exportar():
        q = padres.copy()
        for _ in range(max(1, t.bit_length())):
            q = q[q]
        return q[m].astype(np.uint16)

    # Los contactos previos a una contracción se invalidan por su longitud.
    while total > limite and cola:
        _, i, j, n = heapq.heappop(cola)
        if i not in grafo[j] or grafo[j][i][0] != n:
            continue
        if area[i] < area[j]:
            i, j = j, i
        area[i] += area[j]
        padres[j] = i
        total -= n
        del grafo[i][j]
        del grafo[j][i]
        for o, (ni, p) in grafo[j].items():
            a, b = grafo[i].get(o, (0, 0))
            insertar(i, o, ni + a, (ni * p + a * b) / (a + ni))
            del grafo[o][j]
        grafo[j].clear()
    return exportar()


def refinar(m, grad, iteraciones=4):
    dy, dx = grad
    v = m.copy()
    # Actualizar por paridad para evitar que dos vecinos se intercambien etiquetas.
    for _ in range(iteraciones):
        for parity in [0, 1]:
            ady = (
                (v[1:-1, 1:-1] != v[:-2, 1:-1])
                | (v[1:-1, 1:-1] != v[2:, 1:-1])
                | (v[1:-1, 1:-1] != v[1:-1, :-2])
                | (v[1:-1, 1:-1] != v[1:-1, 2:])
            )
            y, x = np.nonzero(ady)
            sel = (y + x) % 2 == parity
            y, x = y[sel] + 1, x[sel] + 1
            nb = np.stack([v[y - 1, x], v[y + 1, x], v[y, x - 1], v[y, x + 1]], 1)
            contraste = np.stack([dy[y - 1, x], dy[y, x], dx[y, x - 1], dx[y, x]], 1)
            escala = np.maximum(25, contraste.mean(axis=1, keepdims=True))
            coste = 1 / (1 + (contraste / escala) ** 2)
            ganancia = np.sum(
                (nb[:, :, None] == nb[:, None, :]) * coste[:, None, :], axis=2
            )
            gana = ganancia.argmax(1)
            mejores = np.arange(len(y)), gana
            cambiar = ganancia[mejores] > ((nb == v[y, x, None]) * coste).sum(1) + 0.02
            v[y[cambiar], x[cambiar]] = nb[mejores][cambiar]
    return v


def separar(im):
    h, w = im.shape[:2]
    if min(h, w) < 12:
        return segmentar.jerarquia(im, "regiones", 2048)
    paso = max(1, int(np.ceil(np.sqrt(h * w / 1_800_000))))
    reducida = (
        im
        if paso == 1
        else cv2.resize(
            im,
            ((w + paso - 1) // paso, (h + paso - 1) // paso),
            interpolation=cv2.INTER_AREA,
        )
    )
    suave = cv2.bilateralFilter(reducida, 7, 30, 2)
    base = segmentar.jerarquia(suave, "regiones", 200)
    grad = respaldos(reducida)
    agrupada = fundir(base, grad)
    mapa = refinar(agrupada, grad, 3)
    if paso == 1:
        return mapa
    # Al ampliar las etiquetas, conservar el centro de cada celda. Se
    # trabaja con ventanas solapadas solo durante el cálculo de energía.
    # El margen cubre el núcleo gaussiano y las iteraciones de paridad.
    del grad, base, agrupada
    etiquetas = cv2.resize(mapa, (w, h), interpolation=cv2.INTER_NEAREST_EXACT)
    final = np.empty_like(etiquetas)
    iteraciones = paso + 2
    margen = 26 + 2 * iteraciones
    for y in range(0, h, 896):
        for x in range(0, w, 896):
            p, q = max(0, y - margen), max(0, x - margen)
            caja = np.s_[p : y + 896 + margen, q : x + 896 + margen]
            ajuste = refinar(etiquetas[caja], respaldos(im[caja]), iteraciones)
            final[y : y + 896, x : x + 896] = ajuste[
                y - p : y - p + min(896, h - y), x - q : x - q + min(896, w - x)
            ]
    return final
