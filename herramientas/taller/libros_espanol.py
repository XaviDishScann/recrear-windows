"""Lector independiente de una palabra. Ocho vistas, sin diccionario ni renglón."""
from collections import Counter
from functools import lru_cache

@lru_cache(maxsize=1)
def modelos():
    from lectura import motor
    m,dic,_=motor()
    return m,dic

def reconocer(im):
    import numpy as np
    from libros_vistas import inferir,elegir
    from libros_tilde import corregir
    a=np.asarray(im.convert('L'))
    if min(a.shape)<3:raise ValueError('El recorte es demasiado pequeño.')
    m,dic=modelos()
    vistas=inferir(m,dic,a)
    texto=elegir(vistas,a)
    return texto,Counter(x[0] for x in vistas),corregir(a,texto,vistas)
