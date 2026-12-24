"""Recuperación de cortes por exposición parcial antes de la fusión principal."""

import numpy as np
from optica import vegetacion as v
from optica.curvas_motor import contacto_suficiente, preparar, proteger, separar
from optica.curvas_proteger import islas


def visibles(im, m, origen=None):
    if not contacto_suficiente(m):
        return m, {"islas": [], "motivo": "contacto escaso"}
    if origen is None:
        origen = preparar(im, v.segmentar(im))
    plan, datos = origen
    if datos is None:
        return m, {"islas": [], "motivo": "rama aislada"}
    z, t, mcl = datos
    usadas = [r for r in islas(im, z, t, plan) if proteger(r[0])]
    antes = separar(plan, usadas)
    # Cada componente fina tiene un padre inequívoco antes de corregir posiciones.
    finas = v._fusion(mcl, 0.035)
    propuestas = []
    for r, p in islas(im, finas, t, antes):
        if (
            r["continua"] > 0.69
            and r["convexidad"] > 0.70
            and r["relleno"] > 0.5
            and r["fuertes"] > 0.60
            and r["exterior"] > 0.055
            and r["otro"] > 10
        ):
            propuestas.append((r, p))
    siguiente = m.copy()
    evid = []
    for j, (r, p) in enumerate(propuestas, int(m.max()) + 1):
        if j > 65535:
            break
        votos = np.bincount(m.ravel()[p])
        mayor = int(votos.argmax())
        confianza = float(votos[mayor] / len(p))
        # Rechazar cortes que crucen una frontera reajustada.
        # Isla interior entre dos superficies, sin contacto exterior ni triple punto.
        simple = r["fondo"] == 0 and r["toques"] == 2 and r["otro"] < r["largo"]
        aceptar = bool(
            simple
            and mayor
            and confianza == 1
            and np.count_nonzero(m == mayor) > len(p)
        )
        if aceptar:
            q = p[m.ravel()[p] == mayor]
            siguiente.ravel()[q] = j
        evid.append(
            {
                "proporcion": confianza,
                "padre": mayor,
                "aceptada": aceptar,
                "longitud": r["largo"],
                "contraste": r["contraste"],
                "contactos": int(r["toques"]),
                "fondo": int(r["fondo"]),
            }
        )
    return siguiente, {"islas": evid}
