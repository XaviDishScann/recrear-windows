"""Ciclos sobre la rejilla y redondeo local con cúbicas que preservan centros."""

from base64 import b64encode

import cv2
import numpy as np
from optica.bloques import contar


def ciclos(m):
    h, w = m.shape
    paso = w + 1
    vertices = (h + 1) * paso
    piezas = []

    def agregar(ids, o, d):
        piezas.append(
            (ids.astype(np.int64) * vertices + o, np.full(len(ids), d, np.int8))
        )

    y, x = np.nonzero(m[1:] != m[:-1])
    o = (y + 1) * paso + x
    agregar(m[y + 1, x], o, 0)
    agregar(m[y, x], o + 1, 2)
    y, x = np.nonzero(m[:, 1:] != m[:, :-1])
    o = y * paso + x + 1
    agregar(m[y, x], o, 1)
    agregar(m[y, x + 1], o + paso, 3)
    x, y = np.arange(w), np.arange(h)
    agregar(m[0], x, 0)
    agregar(m[-1], h * paso + x + 1, 2)
    agregar(m[:, 0], (y + 1) * paso, 3)
    agregar(m[:, -1], y * paso + w, 1)
    clave, d = map(np.concatenate, zip(*piezas))
    if len(d) > 1800000:
        raise ValueError("Demasiados segmentos para la exportación local")
    idx = np.argsort(clave, kind="stable")
    clave, d = clave[idx], d[idx]
    fin = clave + np.array([1, paso, -1, -paso])[d]
    sig = np.searchsorted(clave, fin)
    if not np.array_equal(clave[sig], fin):
        raise ValueError("Contorno abierto")
    # En una unión por un vértice se elige la vuelta a la derecha.
    doble = clave[np.minimum(sig + 1, len(d) - 1)] == fin
    doble &= sig + 1 < len(d)
    sig[doble & ((d[sig] - d) % 4 != 1)] += 1
    if not (np.bincount(sig, minlength=len(sig)) == 1).all():
        raise ValueError("El contorno no es una unión de ciclos")
    nv = clave % vertices
    _, indice, grado = np.unique(nv, return_inverse=True, return_counts=True)
    firme = (
        (grado[indice] > 2)
        | (nv % paso == 0)
        | (nv % paso == w)
        | (nv // paso == 0)
        | (nv // paso == h)
    )
    giro = d != d[sig]
    siguiente = sig.tolist()
    for k in range(len(d)):
        if siguiente[k] < 0:
            continue
        j = k
        lista = []
        while siguiente[j] >= 0:
            u = siguiente[j]
            siguiente[j] = -1
            lista.append(j)
            j = u
        if j != k:
            raise ValueError("Ciclo sin cerrar")
        a = np.asarray(lista)
        a = sig[a[giro[a]]]
        y, x = np.divmod(nv[a], paso)
        yield int(clave[k] // vertices), np.stack((x, y), axis=1), firme[a], len(lista)


def contorno(p, firme):
    # Acotar el radio a 0,46 px mantiene el arco fuera de los centros.
    u = np.roll(p, 1, axis=0) - p
    v = np.roll(p, -1, axis=0) - p
    cortos = np.minimum(abs(u).sum(1), abs(v).sum(1))
    radios = np.where(
        firme, 0, np.where(cortos == 1, 46, np.where(cortos < 4, 33, 15))
    )[:, None]
    resto = (radios * 448 + 500) // 1000
    p = p * 100
    u, v = np.sign(u), np.sign(v)
    a = p + radios * u
    b = p + radios * v
    c = p + resto * u
    e = p + resto * v
    partes = []
    for i, (x, y, s, t, k, l, g, h) in enumerate(np.hstack((a, c, e, b)).tolist()):
        partes.append(f"{'L' if i else 'M'}{x} {y}")
        if x != g or y != h:
            partes.append(f"C{s} {t} {k} {l} {g} {h}")
    return "".join(partes) + "Z", int(np.count_nonzero(radios))


def exportar(destino, im, m, orden):
    h, w = m.shape
    grupos = {}
    cajas = {}
    unitarias = vertices = arcos = 0
    for k, p, firme, n in ciclos(m):
        d, curvas = contorno(p, firme)
        grupos.setdefault(k, []).append(d)
        minimo, maximo = p.min(0), p.max(0)
        if k in cajas:
            minimo = np.minimum(minimo, cajas[k][0])
            maximo = np.maximum(maximo, cajas[k][1])
        cajas[k] = minimo, maximo
        unitarias += n
        vertices += len(p)
        arcos += curvas
    ids = ([0] if 0 in grupos else []) + list(orden)
    if len(ids) != len(grupos) or set(ids) != grupos.keys():
        raise ValueError("El orden no concuerda con las etiquetas")
    conteo = contar(m).clip(min=1)
    colores = np.column_stack(
        [contar(m, pesos=im[:, :, canal]) / conteo for canal in (2, 1, 0)]
    )
    raiz = (
        f'<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" '
        f'width="{w}" height="{h}" viewBox="0 0 {w * 100} {h * 100}">\n'
    )
    with (
        (destino / "formas.svg").open("x", encoding="utf8") as formas,
        (destino / "capas.svg").open("x", encoding="utf8") as capas,
    ):
        formas.write(raiz)
        capas.write(raiz)
        for k in ids:
            col = bytes(np.rint(colores[k]).astype(np.uint8)).hex()
            (x, y), (u, v) = cajas[k]
            recorte = im[y:v, x:u].copy()
            recorte[m[y:v, x:u] != k] = 0
            bien, b = cv2.imencode(".png", recorte)
            if not bien:
                raise ValueError("Error al codificar textura")
            d = "".join(grupos[k])
            formas.write(
                f'<path id="pieza-{k}" fill="#{col}" fill-rule="evenodd" d="{d}"/>\n'
            )
            capas.write(
                f'<defs><clipPath id="zona-{k}"><path clip-rule="evenodd" fill-rule="evenodd" shape-rendering="crispEdges" d="{d}"/></clipPath></defs>\n'
                f'<g id="pieza-{k}" clip-path="url(#zona-{k})"><image x="{100 * x}" y="{100 * y}" '
                f'width="{100 * (u - x)}" height="{100 * (v - y)}" xlink:href="data:image/png;base64,'
            )
            capas.write(b64encode(b).decode("ascii") + '"/></g>\n')
        formas.write("</svg>\n")
        capas.write("</svg>\n")
    return dict(
        piezas=len(ids),
        segmentos_de_entrada=unitarias,
        vertices=vertices,
        cubicas=arcos,
        textura="capas.svg conserva el PNG en máscaras. formas.svg usa colores medios sin imagen.",
    )
