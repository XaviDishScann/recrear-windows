"""Jerarquía de contactos sobre la cuadrícula nativa y dos escalas gaussianas."""

import cv2
import numpy as np
from optica.bloques import contar


def aristas(m):
    w = m.shape[1]
    for a, s in ((m, w), (m.T, 1)):
        y, x = np.nonzero((a[:-1] != a[1:]) & (a[:-1] != 0) & (a[1:] != 0))
        p = (y * w + x if s == w else x * w + y).astype(np.int32)
        yield p, p + s


def evidencia(im, m):
    """Cada arista se puntúa en las tres escalas, sin cambiar su posición."""
    h, w = m.shape
    n = int(m.max()) + 1
    area = contar(m, minlength=n)
    per = np.zeros(n, np.int64)
    for a in (m, m.T):
        y, x = np.nonzero(a[:-1] != a[1:])
        for i in (0, 1):
            per += np.bincount(a[y + i, x], minlength=n)
    pp, qq = map(np.concatenate, zip(*aristas(m)))
    u, v = m.ravel()[pp], m.ravel()[qq]
    key = np.minimum(u, v).astype(np.int64) * n + np.maximum(u, v)
    pares, inversa, k = np.unique(key, return_inverse=True, return_counts=True)
    if len(k) == 0:
        return []
    y, x = np.divmod(pp, w)
    dy = (qq - pp == w).astype(np.int32)
    dx = 1 - dy
    canales = []
    for escala in (1, 2, 4):
        if escala > 1:
            im = cv2.pyrDown(im)
        # Expandir la normal para medir contraste a ambos lados del contacto.
        r = escala - 1
        i = np.clip((y - r * dy + escala // 2) // escala, 0, len(im) - 1)
        j = np.clip((x - r * dx + escala // 2) // escala, 0, im.shape[1] - 1)
        t = np.minimum((y + escala * dy + escala // 2) // escala, len(im) - 1)
        s = np.minimum((x + escala * dx + escala // 2) // escala, im.shape[1] - 1)
        d = np.max(np.abs(im[i, j].astype(np.int16) - im[t, s]), axis=1)
        canales.append(
            np.bincount(inversa, weights=np.minimum(1.0, d / 40.0), minlength=len(k))
            / k
        )
    out = []
    for z, clave in enumerate(pares):
        a, b = divmod(int(clave), n)
        if area[b] < area[a]:
            a, b = b, a
        f, medio, grueso = [float(x[z]) for x in canales]
        fr = float(k[z] / max(per[a], 1))
        ancho = float(area[a] / max(per[a], 1))
        fuerza = 0.45 * f + 0.35 * medio + 0.2 * grueso
        out.append(
            dict(
                a=a,
                b=b,
                longitud=int(k[z]),
                area=int(area[a]),
                fraccion=fr,
                ancho=ancho,
                escala1=f,
                escala2=medio,
                escala4=grueso,
                fuerza=fuerza,
                saliencia=fuerza + 0.20 * (1.0 - fr) + 0.13 * min(1.0, ancho / 3.0),
            )
        )
    return sorted(out, key=lambda r: (r["saliencia"], r["a"], r["b"]))


def contraer(n, pares, umbral):
    padre = list(range(n))

    def raiz(i):
        while i != padre[i]:
            padre[i] = padre[padre[i]]
            i = padre[i]
        return i

    for r in pares:
        if r["saliencia"] > umbral:
            break
        a, b = raiz(r["a"]), raiz(r["b"])
        if a != b:
            padre[a] = b
    return np.array([raiz(i) for i in range(n)], np.uint16)


def jerarquia(im, m):
    pares = evidencia(im, m)
    arbol = [contraer(int(m.max()) + 1, pares, t) for t in (0.45, 0.65, 0.88)]
    # Nunca sobrescribir la partición nativa. En los siguientes pasos se pueden
    # rechazar fusiones en cualquiera de los tres niveles.
    seguro = consenso(arbol[0], pares)
    return {"pares": pares, "arbol": arbol, "propuesta": seguro[m]}


def consenso(tabla, pares):
    """Mantener separadas agrupaciones con un contacto largo o contraste persistente.

    La ventana más ancha ocupa dos muestras por lado a escala 4. Una
    discontinuidad más larga exige revisión en conjunto antes de absorberla.
    """
    veto = set()
    # Solo cuentan vecinos interiores. Una punta junto al fondo carece de
    # evidencia de que haya dos piezas en disputa.
    vecinos = np.zeros(len(tabla), np.int32)
    for r in pares:
        vecinos[r["a"]] += 1
        vecinos[r["b"]] += 1
    for r in pares:
        a, b = r["a"], r["b"]
        if tabla[a] != tabla[b]:
            continue
        fuerza = max(r["escala1"], r["escala2"], r["escala4"])
        # Un punto entre dos vecinos distintos puede pertenecer a un extremo
        # estrecho. Sin mayoría espacial debe sobrevivir al contraste de escala.
        if (r["area"] > 1 and (r["longitud"] > 16 or fuerza > 1 / 3)) or (
            r["area"] == 1 and vecinos[a] >= 2 and r["fraccion"] <= 0.5 and fuerza > 0.5
        ):
            veto.add(int(tabla[a]))
    return np.array(
        [i if int(t) in veto else t for i, t in enumerate(tabla)], np.uint16
    )
