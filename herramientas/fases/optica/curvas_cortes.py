"""Funciones de curvas_cortes. Adaptadas del piloto de superficies de Recrear."""

import numpy as np
from scipy.sparse import csr_matrix
from scipy.sparse.csgraph import breadth_first_order, maximum_flow

from .estudio_fp_consenso import proyectar


def resolver(unario, i, j, peso):
    """Mínimo de sum(u_i x_i) + sum(w_ij |x_i-x_j|). 1 corresponde a fuente."""
    n = len(unario)
    if not np.any(unario < 0):
        return np.zeros(n, bool)
    a, b = np.flatnonzero(unario < 0), np.flatnonzero(unario > 0)
    desde = np.concatenate((np.full_like(a, n), b, i, j))
    hasta = np.concatenate((a, np.full_like(b, n + 1), j, i))
    c = np.concatenate((-unario[a], unario[b], peso, peso)).astype(np.int32)
    grafo = csr_matrix((c, (desde, hasta)), shape=(n + 2, n + 2))
    flujo = maximum_flow(grafo, n, n + 1, method="dinic")
    residual = grafo - flujo.flow
    residual.eliminate_zeros()
    alcanzados = breadth_first_order(
        residual, n, directed=True, return_predecessors=False
    )
    lado = np.zeros(n + 2, bool)
    lado[alcanzados] = True
    sel = lado[:n]
    coste = int(unario[sel].sum()) + int(peso[sel[i] != sel[j]].sum())
    if coste != flujo.flow_value + int(unario[a].sum()) or lado[-1]:
        raise ArithmeticError("El corte no coincide con el flujo")
    return sel


def _contactos(plan):
    """Las dos regiones que comparten cada arista participan en la franja."""
    w = plan.shape[1]
    puntos = []
    for eje, m in enumerate((plan, plan.T)):
        y, x = np.nonzero((m[:-1] != m[1:]) & (m[:-1] != 0) & (m[1:] != 0))
        p = (x * w + y if eje else y * w + x).astype(np.int32)
        puntos.extend((p, p + (1 if eje else w)))
    return np.unique(np.concatenate(puntos))


class Franjas:
    """Los cruces comparten variables y vecinos con las curvas incidentes."""

    def __init__(self, im, plan, previo=None, radio=2):
        h, w = plan.shape
        self.plan = plan
        p = _contactos(plan)
        self.grupos = []
        if not p.size:
            return
        y, x = np.divmod(p, w)
        p = p[(y > radio) & (y < h - radio - 1) & (x > radio) & (x < w - radio - 1)]
        if not p.size:
            return
        base = plan.ravel()
        offsets = np.array(
            [
                a * w + b
                for a in range(-radio, radio + 1)
                for b in range(-radio, radio + 1)
            ],
            np.int32,
        )
        # Nodos de las alternativas junto a cada lado de la interfaz.
        indice = np.argsort(base[p], kind="stable")
        grupos = np.split(p[indice], np.flatnonzero(np.diff(base[p[indice]])) + 1)
        for g in grupos:
            q = np.unique((g[:, None] + offsets).ravel())
            self.grupos.append((base[g[0]], q[base[q] != 0]))
        self.p = np.unique(np.concatenate([q for _, q in self.grupos]))
        self.grupos = [
            (alpha, np.searchsorted(self.p, q).astype(np.int32))
            for alpha, q in self.grupos
        ]
        pasos = np.array([-1, 1, -w, w], np.int32)
        self.vec = self.p[:, None] + pasos
        img = im.reshape(-1, 3)
        d = img[self.vec].astype(np.float32) - img[self.p, None, :]
        self.d = np.einsum("ijk,ijk->ij", d, d)
        self.discontinuidad = None
        if previo is not None:
            f = previo.ravel()
            self.discontinuidad = f[self.vec] != f[self.p, None]
        self.vecinos = np.searchsorted(self.p, self.vec).astype(np.int32)
        ok = (self.vecinos < len(self.p)) & (
            self.p[np.minimum(len(self.p) - 1, self.vecinos)] == self.vec
        )
        self.vecinos[~ok] = len(self.p)

    def ajustar(self, escala=18, ancla=16, suelo=8, interior=1.0, vueltas=2):
        if not self.grupos:
            return self.plan.copy()
        original = self.plan.ravel()
        f = original.copy()
        pesos = suelo + 256.0 / (1.0 + self.d / (escala**2))
        if self.discontinuidad is not None:
            pesos *= np.where(self.discontinuidad, 1.0, interior)
        pesos = np.rint(pesos).astype(np.int32)
        pesos[original[self.vec] == 0] = 0
        indices = np.full(len(self.p) + 1, -1, np.int32)
        for _ in range(vueltas):
            cambios = 0
            for alpha, sub in self.grupos:
                u = sub[f[self.p[sub]] != alpha]
                if not len(u):
                    continue
                pos = self.p[u]
                indices[u] = np.arange(len(u), dtype=np.int32)
                v = indices[self.vecinos[u]]
                indices[u] = -1
                actuales = f[pos]
                lados = f[self.vec[u]]
                w = pesos[u]
                d = (lados != actuales[:, None]).astype(np.int32)
                # Duplicar la energía para que los coeficientes sean enteros.
                # Vecino fijo: coste al cambiar menos coste al mantener.
                # Vecino libre: -w*d en ambos vértices y w*(2-d) entre ellos.
                fijo = (lados != alpha).astype(np.int32)
                unario = (
                    2
                    * ancla
                    * (
                        (original[pos] != alpha).astype(np.int32)
                        - (original[pos] != actuales)
                    )
                )
                unario += np.sum(
                    w * np.where(v < 0, 2 * (fijo - d), -d), axis=1, dtype=np.int32
                )
                i, k = np.nonzero((v > np.arange(len(u))[:, None]) & (w > 0))
                j = v[i, k]
                cambio = resolver(unario, i, j, w[i, k] * (2 - d[i, k]))
                f[pos[cambio]] = alpha
                cambios += int(cambio.sum())
            if not cambios:
                break
        return proyectar(self.plan, f.reshape(self.plan.shape))
