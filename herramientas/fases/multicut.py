"""Multicut ampliado binario. Solo el grafo local establece conectividad.

x=1 indica separación. Un corte positivo cuesta y una arista negativa premia
separar. Las desigualdades de ciclos, caminos y cortes se incorporan al hallar
una contradicción. La mejor solución factible se conserva incluso al alcanzar
una cuota. No se decide en función del tiempo de reloj.
"""

from collections import deque
from operator import index

import numpy as np
from scipy.optimize import Bounds, LinearConstraint, milp
from scipy.sparse import coo_matrix

MAX_ARISTAS = 6000
MAX_RONDAS = 32
MAX_FILAS = 12000
MAX_COEF = 250000
MAX_NODOS_MIP = 500


def _grafo(n, locales, lejanos):
    pares = {}
    for lista in (locales, lejanos):
        for a, b, c in lista:
            a, b, c = index(a), index(b), index(c)
            if not 1 <= a <= n or not 1 <= b <= n or a == b:
                raise ValueError(
                    "Las aristas deben unir dos etiquetas distintas entre 1 y n."
                )
            uv = min(a, b), max(a, b)
            pares[uv] = pares.get(uv, 0) + c
    return pares


def _componentes(n, aristas, nl, x):
    padres = list(range(n + 1))
    vecinos = {}

    def raiz(a):
        while a != padres[a]:
            padres[a] = padres[padres[a]]
            a = padres[a]
        return a

    for i in range(nl):
        if x[i]:
            continue
        a, b = aristas[i]
        vecinos.setdefault(a, []).append((b, i))
        vecinos.setdefault(b, []).append((a, i))
        u, v = raiz(a), raiz(b)
        padres[max(u, v)] = min(u, v)
    return [raiz(a) for a in range(n + 1)], vecinos


def _camino(vecinos, a, b):
    cola = deque([a])
    padre = {a: None}
    while b not in padre:
        cola_origen = cola.popleft()
        for u, e in vecinos[cola_origen]:
            if u not in padre:
                padre[u] = cola_origen, e
                cola.append(u)
    camino = []
    while b != a:
        b, e = padre[b]
        camino.append(e)
    return tuple(sorted(camino))


def resolver(n, locales, lejanos):
    """Devuelve tabla de representantes uint16 (0 intacto) y metadatos JSON."""
    n = index(n)
    if not 0 <= n <= 65535:
        raise ValueError("Se requieren entre 0 y 65535 nodos.")
    base = _grafo(n, locales, ())
    c = _grafo(n, (), lejanos)
    aristas = sorted(base) + sorted(c.keys() - base.keys())
    nl, m = len(base), len(aristas)
    pesos = [base.get(e, 0) + c.get(e, 0) for e in aristas]
    tabla = np.arange(n + 1, dtype=np.uint16)
    inicial = sum(pesos)
    mejor = inicial
    datos = {
        "nodos": n,
        "locales": nl,
        "lejanos": m - nl,
        "coste_inicial": inicial,
        "ciclos": 0,
        "caminos": 0,
        "cortes": 0,
        "rondas": 0,
    }

    def fin(estado):
        return tabla, {
            **datos,
            "estado": estado,
            "optimo": estado == "optimo",
            "coste": mejor,
            "fusiones": int(n + 1 - len(np.unique(tabla))),
        }

    if m > MAX_ARISTAS or sum(map(abs, pesos)) * (m + 1) + m >= 2**50:
        return fin("capacidad")
    # Desempate exacto por más aristas separadas, sin modificar el coste primario.
    objetivo = np.array([p * (m + 1) - 1 for p in pesos], dtype=float)
    x = objetivo < 0
    filas, cols, signos, limites = [], [], [], []
    vistas = set()
    for ronda in range(MAX_RONDAS + 1):
        etiqueta, vecinos = _componentes(n, aristas, nl, x)
        factible = [etiqueta[a] != etiqueta[b] for a, b in aristas]
        coste = sum(w for w, sep in zip(pesos, factible, strict=True) if sep)
        if coste < mejor:
            mejor = coste
            tabla = np.array(etiqueta, dtype=np.uint16)
        # Cada solución del problema relajado proporciona una cota inferior.
        if mejor == sum(w for w, sep in zip(pesos, x, strict=True) if sep):
            return fin("optimo")
        if ronda == MAX_RONDAS:
            return fin("rondas")
        frontera = {}
        for i, (a, b) in enumerate(aristas[:nl]):
            if factible[i]:
                frontera.setdefault(etiqueta[a], []).append(i)
                frontera.setdefault(etiqueta[b], []).append(i)
        previo = len(limites)
        for i, (a, b) in enumerate(aristas):
            if bool(x[i]) == factible[i]:
                continue
            if x[i]:
                # x_i <= suma(x_e en camino local sin cortes).
                condiciones = [
                    ("ciclos" if i < nl else "caminos", _camino(vecinos, a, b), 1, 0)
                ]
            else:
                # 1-x_i <= suma(1-x_e en un corte local entre los extremos).
                assert i >= nl
                condiciones = []
                for v in (a, b):
                    corte = tuple(frontera.get(etiqueta[v], ()))
                    condiciones.append(("cortes", corte, -1, len(corte) - 1))
            for tipo, lados, s, tope in condiciones:
                clave = (i, s, lados)
                if clave in vistas:
                    continue
                if len(limites) >= MAX_FILAS or len(cols) + len(lados) + 1 > MAX_COEF:
                    return fin("restricciones")
                vistas.add(clave)
                datos[tipo] += 1
                filas.extend([len(limites)] * (1 + len(lados)))
                cols.append(i)
                cols.extend(lados)
                signos.append(s)
                signos.extend([-s] * len(lados))
                limites.append(tope)
        if len(limites) == previo:
            return fin("sin_avance")
        A = coo_matrix((signos, (filas, cols)), shape=(len(limites), m)).tocsc()
        datos["rondas"] += 1
        res = milp(
            objetivo,
            integrality=1,
            bounds=Bounds(0, 1),
            constraints=LinearConstraint(A, -np.inf, limites),
            options={"node_limit": MAX_NODOS_MIP, "mip_rel_gap": 0.0},
        )
        if res.status != 0 or res.x is None or not np.isfinite(res.x).all():
            return fin("limite_solver" if res.status == 1 else "fallo_solver")
        x = res.x > 0.5
        if np.any(A @ x > limites) or np.max(np.abs(res.x - x.astype(float))) > 1e-5:
            return fin("verificacion")
    raise AssertionError("Número de rondas incoherente")
