"""Trazado de máscaras binarias con verificación externa del SVG completo."""
import cv2
import numpy as np
from resvg_py import svg_to_bytes
from skimage.measure import find_contours

def topologia(a):
    return tuple(cv2.connectedComponents(np.pad(z.astype('uint8'),1,constant_values=k),connectivity=c)[0]-1
                 for z,k,c in [(a,0,8),(~a,1,4)])

def dibujar(contornos,w,h):
    def num(x):
        return f'{x:g}'
    d=''.join('M'+' '.join(num(x)+','+num(y) for x,y in curva)+'Z' for curva in contornos)
    svg=(f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}">'
         f'<path fill-rule="evenodd" d="{d}"/></svg>')
    png=svg_to_bytes(svg_string=svg)
    return svg,cv2.imdecode(np.frombuffer(png,np.uint8),-1)[:,:,3]>=128

def trazar(mascara,tolerancia=0.0):
    h,w=mascara.shape
    curvas=[np.ascontiguousarray(q[:-1,::-1]-.5,dtype=np.float32)
            for q in find_contours(np.pad(mascara,1),.5,fully_connected='high')]
    if not curvas:
        raise ValueError('Máscara vacía')
    def proponer(c,e):
        r=cv2.approxPolyDP(c,e,True).reshape(-1,2)
        return c if len(r)<3 else r
    admisible=max(0,mascara.sum()*tolerancia)
    topo=topologia(mascara)
    def escalon(c):
        sig=np.roll(c,-1,axis=0)
        esquina=np.where(np.floor(c)==c,c,sig)
        giros=np.all(c!=sig,axis=1)
        return esquina[giros]
    for e in [1.2,.85,.65,.49,.36,.2,0,None]:
        # Proteger los componentes pequeños incluso con tolerancia alta.
        simp=([escalon(c) for c in curvas] if e is None else
              [proponer(c,min(e,.2) if len(c)<18 else e) for c in curvas])
        svg,dibujo=dibujar(simp,w,h)
        error=int((mascara!=dibujo).sum())
        if error<=admisible and topologia(dibujo)==topo:
            return svg,(sum(map(len,curvas)),sum(map(len,simp)),error,topo)
    raise ValueError('El trazado no conservó la topología o excedió el error permitido')

def binaria(archivo):
    a=cv2.imread(str(archivo),cv2.IMREAD_UNCHANGED)
    if a.ndim==3:
        b=cv2.cvtColor(a[:,:,:3],cv2.COLOR_BGR2GRAY)
        if a.shape[-1]==4:
            b=np.rint(255.-(255.-b)*a[:,:,3]/255.).astype('uint8')
        a=b
    return a<160
