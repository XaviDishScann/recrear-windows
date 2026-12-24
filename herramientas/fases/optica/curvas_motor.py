"""Funciones de curvas_motor. Adaptadas del piloto de superficies de Recrear."""

import cv2
import numpy as np

from . import gradientes as gd
from . import vegetacion as v
from .curvas_cortes import Franjas
from .curvas_perfiles import mejorar
from .curvas_proteger import islas, reglas, restaurar
from .estudio_fp_validar import refinar


def preparar(im, inicial):
    """Conservar ramas sin agrupación y exponer los dos cortes de la jerarquía."""
    m = np.uint8(inicial != 0)
    if min(m.shape) < 8 or m.size > 30_000_000 or not m.any():
        return inicial, None
    borde = m - cv2.erode(m, gd._CRUZ)
    longitud = np.count_nonzero(borde)
    ext = inter = 0
    for a, b in ((m, inicial), (m.T, inicial.T)):
        ext += np.count_nonzero(a[:-1] != a[1:])
        inter += np.count_nonzero(b[:-1] != b[1:])
    if not 32 <= longitud <= 500000 or (inter - ext) * 16 < ext:
        return gd.mejorar(im, inicial), None
    ids, tonos = gd._paleta(im, m)
    if tonos is None:
        return inicial, None
    k = v._encajar(im, ids, m)
    n = len(tonos) + 1
    contactos = v._contactos(ids, n, 2) + v._contactos(ids, n, 4)
    claves = np.r_[0, tonos]
    bgr = np.column_stack([(claves >> j) & 255 for j in (16, 8, 0)]).astype(np.float64)
    salto = np.linalg.norm(bgr[:, None, :] - bgr[None, :, :], axis=2)
    comunidades = v._mcl(contactos * np.exp(-salto / 90.0), 1.55)[k]
    z = v._fusion(comunidades, 0.083)
    exp = np.bincount(k[borde != 0], minlength=n)
    visible = exp >= max(0.004 * longitud, 0.06 * exp.max())
    visible[0] = False
    testigos = visible[ids]
    # Plan de referencia simulado. Las islas de z y comunidades se conservan.
    plan = gd._fusion(z, testigos)
    if plan is None or plan.min() == plan.max():
        return inicial, None
    return plan, (z, testigos, comunidades)


def separar(plan, lista):
    pos, valor = restaurar(plan, lista)
    r = plan.copy()
    r.ravel()[pos] = valor
    return r


def contacto_suficiente(plan):
    """Reevaluar en el plan el umbral de contacto del motor de pigmentos."""
    ext = inter = 0
    for m in (plan, plan.T):
        a, b = m[:-1], m[1:]
        borde = np.count_nonzero((a == 0) != (b == 0))
        ext += borde
        inter += np.count_nonzero(a != b) - borde
    return inter > 0 and 16 * inter >= ext


def proteger(r, mayoria=True):
    """La geometría por sí sola no basta en ausencia de pigmento expuesto.

    En la zona ambigua del voto de contraste (45–55 %) se mantiene la unión
    salvo que haya evidencia independiente de exposición del pigmento.
    """
    if not reglas(r)["proteger"]:
        return False
    return not mayoria or r["testigos"] > 0.06 or r["fuertes"] >= 0.55


def resolver_curvas(im, plan, datos, controles=None, *, estable=True, mayoria=True):
    """Procesar las curvas candidatas y cerrar la partición en la rejilla original."""
    if estable and not contacto_suficiente(plan):
        if controles is not None:
            controles.update(
                ajuste_curvas=0, mayoria=int(mayoria), protegidas=0, grafo=0, perfiles=0
            )
        return refinar(im, plan)
    if datos is not None:
        z, t, _ = datos
        candidatas = [u for u in islas(im, z, t, plan) if proteger(u[0], mayoria)]
        pre = separar(plan, candidatas)
    else:
        z = None
        candidatas = []
        pre = plan
    b = refinar(im, pre)
    g = Franjas(im, b, z).ajustar(16, 184, 2, 1.15)
    p = mejorar(im, g)
    if controles is not None:
        controles.update(
            ajuste_curvas=1,
            mayoria=int(mayoria),
            protegidas=len(candidatas),
            grafo=int(np.count_nonzero(b != g)),
            perfiles=int(np.count_nonzero(g != p)),
        )
    return p
