"""Valida un cambio pequeño de espaciado con el ajuste fijo y el flexible."""
from galeria import aceptar
from fuentes_espaciado import afinar


def separada(q):
    # El ajuste adicional solo es admisible si la segunda distancia es al
    # menos el doble de la primera tanto antes como después de mover las zonas.
    return len(q)>=2 and q[1][0]-q[0][0]>=max(.02,q[0][0])


def confirmar(banco,imagen,base):
    if aceptar(base) or not separada(base):
        return base
    ajustada=afinar(banco,imagen,base)
    if aceptar(ajustada) and separada(ajustada) and ajustada[0][1]==base[0][1]:
        return ajustada
    return base
