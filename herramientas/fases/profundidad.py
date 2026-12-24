"""Orden parcial por uniones en T y continuaciones geométricas hipotéticas.

Las coordenadas son esquinas de píxeles, como en contactos. La etiqueta cero
ayuda a detectar brazos exteriores, pero no es una pieza ordenable. El orden
lineal desempata por identificador entre nodos disponibles sin añadir evidencia.
"""

from collections import defaultdict
from heapq import heapify, heappop, heappush

import numpy as np

if __package__:
    from .contactos import extraer
else:
    from contactos import extraer


_DELTA = {"R": 1, "L": -1, "D": 1j, "U": -1j}


def _contactos(im, m, ids):
    # Reservar un identificador temporal para que extraer incluya el exterior.
    if 0 not in ids:
        return extraer(im, m), True
    fondo = next((i for i in range(65535, 0, -1) if i not in ids), None)
    if fondo is None:
        return extraer(im, m), False
    copia = m.copy()
    copia[m == 0] = fondo
    tramos = extraer(im, copia)
    for t in tramos:
        if fondo in (t["a"], t["b"]):
            t["a"], t["b"] = 0, t["a"] + t["b"] - fondo
    return tramos, True


def _tangente(t, inicio):
    """Regresión anclada en la esquina sobre dos ventanas del contorno real."""
    pasos = t["pasos"][:12] if inicio else t["pasos"][-12:][::-1]
    punto = ajuste = 0j
    for i, paso in enumerate(pasos, 1):
        punto += _DELTA[paso] * (1 if inicio else -1)
        ajuste += i * punto
        if i == min(5, len(pasos)):
            cerca = ajuste
    if not cerca or not ajuste or len(pasos) < 4:
        return None
    u, v = cerca / abs(cerca), ajuste / abs(ajuste)
    if (u * v.conjugate()).real < 0.84 or abs(punto) < 0.55 * len(pasos):
        return None
    return (u + v) / abs(u + v)


def _xy(z):
    return [z.real, z.imag]


def _uniones(tramos):
    extremos = defaultdict(list)
    for t in tramos:
        if not t["cerrado"]:
            for k in ("inicio", "fin"):
                extremos[tuple(t[k])].append((t, k == "inicio"))
    for punto, ramas in sorted(extremos.items()):
        if len(ramas) != 3:
            continue
        pares = [(t["a"], t["b"]) for t, _ in ramas]
        if len(set(pares)) != 3 or len(set(sum(pares, ()))) != 3:
            continue
        v = [_tangente(t, ini) for t, ini in ramas]
        info = {
            "punto": list(punto),
            "tramos": [t["id"] for t, _ in ramas],
            "tangentes": [_xy(z) if z else None for z in v],
        }
        if None in v:
            yield dict(info, estado="sin_soporte")
            continue
        # Una T requiere dos brazos en sentidos opuestos y un tercero transversal.
        op = sorted((-(v[i - 2] * v[i - 1].conjugate()).real, i) for i in range(3))
        recta, i = op[-1]
        margen = recta - op[-2][0]
        (frente,) = set(pares[i - 2]).intersection(pares[i - 1])
        info.update(alineacion=recta, margen=margen)
        if margen < 0.18:
            yield dict(info, estado="empate")
        elif recta < 0.90 or max(abs(z[0]) for z in op[:2]) > 0.8:
            yield dict(info, estado="sin_transversal")
        elif not frente:
            yield dict(info, estado="exterior")
        else:
            apoyo = min(12, min(t["aristas"] for t, _ in ramas))
            yield dict(
                info,
                estado="T",
                delante=frente,
                detras=list(pares[i]),
                tallo=i,
                peso=recta * margen * apoyo / 12,
            )


def _orden(ids, uniones):
    votos = defaultdict(list)
    for i, u in enumerate(uniones):
        if u["estado"] == "T":
            for b in u["detras"]:
                if b:
                    votos[u["delante"], b].append(i)
    posibles, descartadas = [], []
    for (a, b), indices in votos.items():
        favor = sum(uniones[i]["peso"] for i in indices)
        contra = sum(uniones[i]["peso"] for i in votos.get((b, a), []))
        r = {"delante": a, "detras": b, "uniones": indices, "peso": favor - contra}
        if r["peso"] <= 0.15 * (favor + contra):
            motivo = (
                "empate" if abs(r["peso"]) <= 0.15 * (favor + contra) else "opuesta"
            )
            descartadas.append(dict(r, motivo=motivo))
        else:
            posibles.append(r)
    hijos = {i: set() for i in ids}
    grado = {i: 0 for i in ids}
    relaciones = []
    for r in sorted(posibles, key=lambda r: (-r["peso"], r["delante"], r["detras"])):
        a, b = r["delante"], r["detras"]
        vistos, pila = {a}, [a]
        while pila and b not in vistos:
            nuevos = hijos[pila.pop()] - vistos
            vistos.update(nuevos)
            pila.extend(nuevos)
        if b in vistos:
            descartadas.append(dict(r, motivo="ciclo"))
            continue
        hijos[b].add(a)
        grado[a] += 1
        relaciones.append(r)
    libres = [i for i in ids if grado[i] == 0]
    sin_prueba = sorted(i for i in libres if not hijos[i])
    heapify(libres)
    orden = []
    while libres:
        i = heappop(libres)
        orden.append(i)
        for j in hijos[i]:
            grado[j] -= 1
            if grado[j] == 0:
                heappush(libres, j)
    return orden, relaciones, descartadas, sin_prueba


def _ocultas(m, uniones, relaciones):
    # Dos tallos del mismo par interrumpidos por la misma pieza. No extrapolar
    # si faltan extremos, cambia el orden o la curva atraviesa otra superficie.
    admitidas = {(r["delante"], r["detras"]) for r in relaciones}
    grupos = defaultdict(list)
    for i, u in enumerate(uniones):
        if u["estado"] != "T":
            continue
        f = u["delante"]
        if all((f, b) in admitidas for b in u["detras"] if b):
            z = complex(*u["punto"])
            v = -complex(*u["tangentes"][u["tallo"]])
            grupos[f, tuple(u["detras"])].append((i, z, v))
    for (f, par), puntos in grupos.items():
        candidatos = []
        for k, (i, p, v) in enumerate(puntos):
            for j, q, w in puntos[k + 1 :]:
                d = abs(q - p)
                if d < 2:
                    continue
                eje = (q - p) / d
                a, b = (v * eje.conjugate()).real, -(w * eje.conjugate()).real
                if min(a, b) >= 0.55:
                    candidatos.append((d * (3 - a - b), i, j, p, q, v, w))
        usados = set()
        for _, i, j, p, q, v, w in sorted(candidatos):
            if i in usados or j in usados:
                continue
            d = abs(q - p)
            c, e = p + v * d / 3, q + w * d / 3
            t = np.linspace(0, 1, int(3 * d) + 1)[1:-1]
            s = 1 - t
            z = s**3 * p + 3 * t * s * (s * c + t * e) + t**3 * q
            x, y = np.floor(z.real).astype(int), np.floor(z.imag).astype(int)
            if (
                x.min() < 0
                or y.min() < 0
                or x.max() >= m.shape[1]
                or y.max() >= m.shape[0]
            ):
                continue
            if np.any(m[y, x] != f):
                continue
            usados.update((i, j))
            yield {
                "hipotesis": True,
                "delante": f,
                "detras": list(par),
                "uniones": [i, j],
                "control": [_xy(u) for u in (p, c, e, q)],
            }


def inferir(im, m):
    """No modifica la partición. Los índices de uniones comienzan en cero."""
    ids = set(np.unique(m).tolist())
    tramos, exterior = _contactos(im, m, ids)
    uniones = list(_uniones(tramos))
    orden, relaciones, descartadas, sin_prueba = _orden(ids - {0}, uniones)
    return {
        "orden": orden,
        "relaciones": relaciones,
        "descartadas": descartadas,
        "sin_prueba": sin_prueba,
        "uniones": uniones,
        "tramos": tramos,
        "exterior_incluido": exterior,
        "ocultas": list(_ocultas(m, uniones, relaciones)),
    }
