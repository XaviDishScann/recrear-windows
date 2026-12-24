"""Contrastar estructura y textura por variación relativa en perfiles axiales."""

import numpy as np
from jerarquico import aristas
from optica.estudio_fp_consenso import proyectar


def perfiles(im, m, detalle=None):
    h, w = m.shape
    a, b = map(np.concatenate, zip(*aristas(m)))
    y, x = np.divmod(a, w)
    ok = (y >= 5) & (y < h - 6) & (x >= 5) & (x < w - 6)
    a, b = a[ok], b[ok]
    p, q = np.r_[a, b], np.r_[b, a]
    f = m.ravel()
    z = im.reshape(-1, 3).astype(np.uint8, copy=False)
    if len(p) > 700000:
        raise ValueError("Demasiados perfiles para el análisis local")
    centro = z[p].astype(np.int16)
    paso = q - p
    eje = np.where(np.abs(paso) == 1, w, 1)
    fuente = f[p]
    otro = f[q]
    vec = p[:, None] + np.array([-w, w, -1, 1])
    apoyo = (f[vec] == otro[:, None]).sum(1)

    # Para cada normal, separar la oscilación acumulada de la variación neta.
    # Una línea decorativa que vuelve a su color inicial tiene baja coherencia.
    def lado(s):
        pos = p[:, None] + (s * paso)[:, None] * np.arange(1, 5)
        muestras = z[pos].astype(np.int16)
        total = np.abs(np.diff(muestras, axis=1)).sum((1, 2))
        neto = np.abs(muestras[:, 0] - muestras[:, -1]).sum(1)
        estable = (f[pos] == (otro if s == 1 else fuente)[:, None]).all(1)
        dist = np.abs(muestras - centro[:, None]).max(2)
        return estable, np.sort(dist, axis=1)[:, 1], total, neto

    i, da, va, na = lado(-1)
    j, db, vb, nb = lado(1)

    # Confirmar el límite en dos recorridos paralelos a la normal.
    def testigo(signo):
        a1 = p + signo * eje
        u = z[a1 - paso].astype(np.int16)
        v = z[a1 + paso].astype(np.int16)
        return (
            (np.abs(u - v).max(1) > 12)
            & (f[a1 - paso] == fuente)
            & (f[a1 + paso] == otro)
        )

    testigos = testigo(1).astype(np.int8) + testigo(-1)
    textura = va - na + vb - nb
    propuesta = (
        i & j & (da >= 22) & (db <= 3) & (apoyo >= 2) & (textura <= 20) & (testigos > 0)
    )
    # Comparaciones repetidas en cruces se descartan aunque tengan buen color.
    idx = np.flatnonzero(propuesta)
    _, inv, num = np.unique(p[idx], return_inverse=True, return_counts=True)
    idx = idx[num[inv] == 1]
    if detalle is not None:
        detalle.update(
            {
                k: v[idx]
                for k, v in dict(
                    p=p,
                    otro=otro,
                    da=da,
                    db=db,
                    apoyo=apoyo,
                    textura=textura,
                    testigos=testigos,
                    va=va,
                    vb=vb,
                    na=na,
                    nb=nb,
                    paso=paso,
                ).items()
            }
        )
    alt = m.copy()
    # Un perfil de color parecido puede estar en otra textura. Exigir coincidencia
    # exacta y variación compatible en las dos orillas para trasladar un píxel.
    equilibrio = (
        (3 * np.minimum(va, vb) >= 2 * np.maximum(va, vb)) & (va > 0) & (vb > 0)
    )
    seguros = idx[(equilibrio & (db == 0) & (testigos == 2))[idx]]
    alt.ravel()[p[seguros]] = otro[seguros]
    salida = proyectar(m, alt)
    return salida, dict(
        perfiles=len(p),
        textura_alta=int(np.sum(textura > 20)),
        firmes=int(np.sum(testigos == 2)),
        propuestas=len(idx),
        alternativa={"pos": p[idx].tolist(), "valor": otro[idx].tolist()},
        aceptados=int(np.count_nonzero(m != salida)),
        planos=int(np.sum((va == 0) & (vb == 0))),
    )
