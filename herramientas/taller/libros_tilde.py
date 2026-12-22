"""Control de trazos agudos sin frecuencia de palabras, idioma vecino ni respuestas."""
from collections import Counter
import cv2
import numpy as np

AGUDA=str.maketrans('aeiouAEIOUàèìòùÀÈÌÒÙ','áéíóúÁÉÍÓÚáéíóúÁÉÍÓÚ')

def corregir(im,t,vistas):
    if not t:return t
    posibles=set()
    votos=Counter(z[0] for z in vistas)
    for i,c in enumerate(t):
        candidato=t[:i]+c.translate(AGUDA)+t[i+1:]
        if c==c.translate(AGUDA):continue
        if votos[candidato]>=2 or (len(t)==1 and c.islower()):posibles.add((i,candidato))
    if len(posibles)!=1:return t
    i,candidato=next(iter(posibles))
    h,w=im.shape
    if h<14:return t
    mascara=cv2.threshold(im,0,1,cv2.THRESH_BINARY_INV|cv2.THRESH_OTSU)[1]
    n,lab,componentes,_=cv2.connectedComponentsWithStats(mascara)
    for j,(x,y,ancho,alto,area) in enumerate(componentes[1:],1):
        if not (y<.16*h and .09*h<=alto<=.37*h and 3<=area<=.11*h*h):continue
        if ancho>alto*1.2 or abs(x+ancho/2-(i+.5)*w/len(t))>.45*w/len(t):continue
        filas,columnas=np.where(lab==j)
        mediana=np.median(filas)
        pendiente=(columnas[filas<=mediana].mean()-columnas[filas>=mediana].mean())/alto
        if pendiente<.035:continue
        if t[i] in 'iI' and (alto<ancho*1.3 or pendiente<.08):continue
        if not mascara[y+alto:,x:x+ancho].any():continue
        return candidato
    return t
