"""Secuencia reproducible del motor óptico. No lee referencias ni archivos de prueba."""


def fases(im, base, hasta=5, evidencia=None, origen=None):
    """Particiones discretas. Los productos continuos se generan en motor_optico.procesar."""
    if not 1 <= hasta <= 5:
        raise ValueError("Para evaluar los ocho pasos usa validar_integracion.py")
    if evidencia is None:
        evidencia = {}
    evidencia["f1"] = {"metodo": "partición por curvas a resolución original"}
    yield "f1", base
    if hasta < 2:
        return
    from jerarquico import jerarquia

    nivel = jerarquia(im, base)
    evidencia["f2"] = {
        "contactos": nivel["pares"],
        "niveles": [k.tolist() for k in nivel["arbol"]],
    }
    yield "f2", nivel["propuesta"]
    if hasta < 3:
        return
    from relaciones import optimizar

    m, g = optimizar(im, base, nivel)
    evidencia["f3"] = g
    yield "f3", m
    if hasta < 4:
        return
    from texturas import perfiles

    t, evidencia["f4"] = perfiles(im, m)
    yield "f4", t
    if hasta < 5:
        return
    from oclusiones import visibles

    v, evidencia["f5"] = visibles(im, t, origen)
    yield "f5", v
