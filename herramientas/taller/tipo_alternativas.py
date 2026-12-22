"""Comprueba en ambos recortes si otra cara explica los mismos píxeles.
El filtro por avances solo propone alternativas. Nunca decide una identidad.
"""
from functools import lru_cache
import numpy as np
import galeria as g

@lru_cache(maxsize=262144)
def ancho(p,c):
    from galeria_ampliada import _fuente
    try:return _fuente(p).getlength(c)
    except (ValueError,OSError):return -1.

def posibles(p,letras,catalogo):
    guia=[ancho(p,c) for c in letras]
    for nombre,ruta in catalogo.items():
        if ruta==p:continue
        if all(abs(ancho(ruta,c)-base)<=1.1 for c,base in zip(letras,guia)):
            yield nombre,ruta

def nativo(ruta,familia,pares,lineas):
    trazos=[]
    for a,t in lineas:
        h,w=g._medida(ruta,familia,t,pares)
        z=round(40*(a.shape[1]-6)/w)
        if not 7<=z<=182:return []
        mejor=1.
        for px in (z,z-1,z+1):
            b=g._plantilla(ruta,familia,t,px,pares)
            d=g._natural(a,b)
            if d<mejor:mejor,figura=d,b
            if d<.08:break
        if mejor>.18:return []
        trazos.append(figura)
    return trazos

def proteger(imgs,textos,opciones,catalogo):
    if not g.aceptar(opciones) or len(textos)<2:return opciones
    minimo,nombre=opciones[0]
    p=catalogo[nombre]
    usados=set(map(ord,''.join(textos)))
    letras=list(dict.fromkeys(''.join(textos).replace(' ','')))[:12]
    alternativas=iter(posibles(p,letras,catalogo))
    primera=next(alternativas,None)
    if primera is None:return opciones
    lineas=[(g._tinta(im),t) for im,t in zip(imgs,textos,strict=True)]
    from itertools import chain
    ruta,fam,_=g._fuente(p)
    modos={}
    for pares in (False,True):
        try:formas=nativo(ruta,fam,pares,lineas)
        except (ValueError,OSError):continue
        if formas:modos[pares]=formas
    if not modos:return opciones
    def distancia(figuras):
        return max(g._natural(a,b) for (a,_),b in zip(lineas,figuras,strict=True))
    # El resultado regional puede estar en otra escala. Las comprobaciones de
    # avance comparan los mismos renderizadores a la misma resolución.
    limite=min(minimo,min(distancia(f) for f in modos.values()))
    pendientes={n:d for d,n in opciones}
    for otro,archivo in chain([primera],alternativas):
        try:
            ruta,fam,letras2=g._fuente(archivo)
            if not usados.issubset(letras2):continue
        except (ValueError,OSError):continue
        for modo,formas in modos.items():
            try:mas=nativo(ruta,fam,modo,lineas)
            except (ValueError,OSError):continue
            if not mas:continue
            prueba=distancia(mas)
            if prueba-limite>=.02:continue
            pendientes[nombre]=limite
            pendientes[otro]=min(pendientes.get(otro,1.),prueba)
            if all(np.array_equal(a,b) for a,b in zip(mas,formas,strict=True)):
                pendientes[nombre]=pendientes[otro]=min(prueba,limite)
            ranking=sorted((d,n) for n,d in pendientes.items())
            if not g.aceptar(ranking):return ranking
            # Si hay una nueva ganadora, aún falta descartar los otros
            # candidatos compatibles antes de aceptar la atribución.
    return sorted((d,n) for n,d in pendientes.items())
