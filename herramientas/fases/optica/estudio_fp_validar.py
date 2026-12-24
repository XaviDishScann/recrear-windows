"""Funciones de estudio_fp_validar. Adaptadas del piloto de superficies de Recrear."""

import numpy as np

from . import estudio_fp_curvas as planas
from . import estudio_fp_tinta as tinta
from .estudio_fp_consenso import afinidad, proyectar


def refinar(im, m):
    """Versión de dos ciclos elegida en Serie05. No requiere referencias."""
    a = proyectar(m, planas.mejorar(im, m))
    b = proyectar(a, tinta.refinar(im, a, 12))
    for i in range(2):
        c = afinidad(im, b)
        d = proyectar(c, planas.mejorar(im, c))
        if i > 0 and np.array_equal(d, b):
            break
        b = proyectar(d, tinta.refinar(im, d, 12))
    return b
