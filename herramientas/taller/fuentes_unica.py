"""Comprobación de una línea con plantillas de mayor tamaño y dos motores.

Los rasgos de la primera búsqueda permanecen como control. Una segunda
rasterización puede aportar evidencia de contornos en otra escala. No se usa
información acerca del origen de la muestra ni umbrales por familia.
"""
from functools import lru_cache
import cv2
import numpy as np
from PIL import ImageFont
import galeria as g

def _plantilla(img):
    a,z=g.firma(img)
    return cv2.convertScaleAbs(a,alpha=255),float(z)

@lru_cache(maxsize=2500)
def _alternativas(archivo,texto):
    ruta,nombre,_=g._fuente(archivo)
    modelos=[]
    for pares in (False,True):
        try:
            img=(g.con_kerning(ruta,nombre,texto,128) if pares
                 else g.render(ImageFont.truetype(str(ruta),128),texto))
            modelos.append(_plantilla(img))
        except (ValueError,OSError,IndexError):continue
    return modelos

def _evaluar(a,z,b,w):
    # Traslación rígida de hasta un píxel para absorber los redondeos de la caja.
    marco=cv2.copyMakeBorder(b,1,1,1,1,cv2.BORDER_CONSTANT)
    x,y=cv2.minMaxLoc(cv2.matchTemplate(marco,a,cv2.TM_CCORR))[3]
    b=marco[y:y+a.shape[0],x:x+a.shape[1]]
    tinta=(a.astype('float32')+b).reshape(a.shape[0],8,-1).sum(axis=(0,2))
    delta=cv2.absdiff(a,b).reshape(a.shape[0],8,-1).sum(axis=(0,2),dtype='float32')
    regional=delta/np.maximum(tinta,.2*tinta.mean())
    general=float(delta.sum()/max(1.,tinta.sum()))+.22*abs(z-w)
    return max(general,float(np.sort(regional)[-2]))

def identificar(banco,img):
    muestras=[g.firma(img)]
    inicial=banco.comparar(muestras)
    originales=banco.unica(muestras,inicial)
    if len(originales)<2 or originales[1][0]-originales[0][0]<1e-6:return originales
    texto=banco.textos[0]
    a,z=_plantilla(img)
    rutas=g.archivos(banco.sistema)
    resultado=[]
    for error,n in originales:
        # La primera medida acota las candidatas a contrastar con otro rasterizador.
        if error<=.35:
            for b,w in _alternativas(rutas[n],texto):
                error=min(error,_evaluar(a,z,b,w))
        resultado.append((error,n))
    return sorted(resultado)
