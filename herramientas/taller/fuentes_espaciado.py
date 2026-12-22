"""Contraste auxiliar de líneas ante redondeos de espaciado entre glifos."""
import cv2
import numpy as np
import galeria as g
from fuentes_unica import _alternativas, _plantilla

# Desplazar dos píxeles en un ancho de 240 equivale al 0,83 % de la longitud.
_DESPLAZAMIENTO=np.abs(np.arange(-2,3))
_CAMBIO=np.abs(np.arange(5)[:,None]-np.arange(5)[None,:])
_COSTE=np.where(_CAMBIO<=1,.006*_CAMBIO,1.)


def _error(a,z,b,w):
    # Una sola traslación vertical, común a todo el texto.
    marco=cv2.copyMakeBorder(b,1,1,2,2,cv2.BORDER_CONSTANT)
    _,y=cv2.minMaxLoc(cv2.matchTemplate(marco,a,cv2.TM_CCORR))[3]
    h,ancho=a.shape
    versiones=np.stack([marco[y:y+h,x:x+ancho] for x in range(5)])
    sumas=(versiones.astype('float32')+a).reshape(5,h,8,-1).sum(axis=(1,3))
    restas=np.abs(versiones.astype('float32')-a).reshape(5,h,8,-1).sum(axis=(1,3))
    local=restas/np.maximum(sumas,.2*sumas.mean(axis=1)[:,None])
    local+=.003*_DESPLAZAMIENTO[:,None]
    # La trayectoria solo admite un píxel de cambio entre zonas adyacentes.
    coste=local[:,0]
    prev=[]
    for j in range(1,8):
        c=coste[:,None]+_COSTE
        prev.append(np.argmin(c,axis=0))
        coste=local[:,j]+np.min(c,axis=0)
    indices=[int(np.argmin(coste))]
    for p in reversed(prev):
        indices.append(int(p[indices[-1]]))
    idx=indices[::-1],np.arange(8)
    regional=float(np.sort(local[idx])[-2])
    global_=float(restas[idx].sum()/max(1.,sumas[idx].sum()))+.22*abs(z-w)
    return max(global_,regional)


def afinar(banco,original,opciones):
    if len(opciones)<2 or g.aceptar(opciones) or opciones[1][0]-opciones[0][0]<1e-6:
        return opciones
    if opciones[0][0]>.28 or len(banco.textos[0])<4:
        return opciones
    tope=g._limite(opciones,8)
    if tope>16:
        return opciones
    a,z=_plantilla(original)
    texto=banco.textos[0]
    rutas=g.archivos(banco.sistema)
    resultado=[]
    for previo,n in opciones[:tope]:
        for b,w in _alternativas(rutas[n],texto):
            previo=min(previo,_error(a,z,b,w))
        resultado.append((previo,n))
    return sorted(resultado+opciones[tope:])
