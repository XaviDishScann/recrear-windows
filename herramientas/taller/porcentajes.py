"""Verificación local opcional. Solo trabaja con los píxeles y alternativas del lector."""
import cv2
import numpy as np
from rutas import PROGRAMA
from PIL import ImageFont,Image,ImageDraw
from functools import lru_cache
import re
def revisar(im,s,alternativas):
    if not s.endswith('%'):return s
    tinta=np.median(im)-im.astype(float)
    contraste=np.percentile(tinta,99.8)
    ruido=1.4826*np.median(abs(tinta))
    u=max(30,min(80,.35*contraste))
    posiciones=np.flatnonzero(np.any(tinta>u,axis=0))
    if len(posiciones)<8:return s
    izq,fin=posiciones[[0,-1]]
    h=np.ptp(np.flatnonzero(np.any(tinta>u,axis=1)))+1
    posibles=[(x-y-1,x,y) for x,y in zip(posiciones[1:],posiciones[:-1]) if .55*h<=fin-x<=1.65*h]
    if not posibles:return s
    gap,r,l=max(posibles)
    texto=s
    if not s.endswith(' %') and s[:-1]+' %' in alternativas:
        con_espacio=s[:-1]+' %'
        if respalda(tinta,h,con_espacio,s):
            texto=con_espacio
    if not texto.endswith(' %'):return texto
    marca=texto[:-2]
    cajas=cv2.connectedComponentsWithStats((tinta[:,:l+1]>u).astype('uint8'))[2][1:]
    largos=[(x,y,w,b,n) for x,y,w,b,n in cajas if b>=h*.56]
    if len(largos)<2:return texto
    base=int(np.median([y+b for _,y,_,b,_ in largos]))
    bajos=[(x,y,w,b) for x,y,w,b,n in cajas if base-.4*h<=y<=base and b<.54*h and w<.42*h and x>min(q[0] for q in largos) and x<max(q[0] for q in largos)]
    bajos=[z for z in bajos if not any(x<=z[0]<x+w for x,y,w,h,n in largos)]
    if len(bajos)!=1:return texto
    x,y,w,b=bajos[0]
    cola=tinta[base:base+2,max(x-1,0):x+w]
    if len(cola)!=2:return texto
    signo=None
    if y+b<=base and (cola.max()<max(.24*contraste,4*ruido) or min(cola.max(axis=1))<.08*contraste):signo='.'
    if y+b>base and min(cola.max(axis=1))>max(.19*contraste,3.7*ruido):signo=','
    if signo:
        variante=re.sub(r'(?<=\d)[.,:] ?(?=\d)',signo,marca)+' %'
        if variante!=texto and variante in alternativas:
            if len(variante)==len(texto) or respalda(tinta,h,variante,texto):
                texto=variante
    return texto

# Galería de contraste, limitada para que el coste de una discrepancia sea acotado.
_COMUNES=('arimo','lato','tinos','inter','open-sans','cousine','carlito','source-sans-3',
          'noto-sans','noto-serif','roboto','ubuntu','roboto-mono','ibm-plex-sans')
@lru_cache(maxsize=24)
def _datos(nombre,peso):
    p=PROGRAMA/f'fuentes/{nombre}/files/{nombre}-latin-{peso}-normal.woff2'
    return p.read_bytes() if p.is_file() else b''

@lru_cache(maxsize=180)
def _tipo(nombre,peso,px):
    from io import BytesIO
    b=_datos(nombre,peso)
    if not b:return None
    return ImageFont.truetype(BytesIO(b),px)

def _medir(tinta,energia,f,t):
    x,y,r,b=f.getbbox(t)
    if not (1<=r-x<=tinta.shape[1]+4 and 1<=b-y<=tinta.shape[0]+4):return 0.
    dibujo=Image.new('L',(r-x,b-y))
    ImageDraw.Draw(dibujo).text((-x,-y),t,font=f,fill=255)
    caja=dibujo.getbbox()
    if not caja:return 0.
    a=np.asarray(dibujo.crop(caja),dtype='float32')
    if any(i>j for i,j in zip(a.shape,tinta.shape)):return 0.
    return cv2.matchTemplate(tinta,a,cv2.TM_CCORR).max()/(energia*np.linalg.norm(a))

def respalda(tinta,h,alternativa,original):
    if not 5<=h<=36 or max(len(alternativa),len(original))>30:return False
    a=np.maximum(tinta,0).astype('float32')
    energia=np.linalg.norm(a)
    if energia<1:return False
    for n in _COMUNES:
        for peso in (400,700):
            try:
                f=_tipo(n,peso,32)
                if f is None:continue
                _,y,_,b=f.getbbox(alternativa)
                tam=round(h*32/max(b-y,1))
                for px in (tam,tam-1,tam+1):
                    f=_tipo(n,peso,px)
                    score=_medir(a,energia,f,alternativa)
                    if score>.92 and score-_medir(a,energia,f,original)>.06:return True
            except (OSError,ValueError):continue
    return False
