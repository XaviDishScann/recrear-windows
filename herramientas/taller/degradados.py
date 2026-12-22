"""Ajuste por proyección variable de dos colores en RGB. Verificación con resvg."""
import cv2
import numpy as np
from scipy.optimize import least_squares
from resvg_py import svg_to_bytes

def distancia(tipo, p, x, y):
    if tipo=='radial':
        u,v,r=p
        return np.hypot(x-u,y-v)/r
    return x*p[0]+y*p[1]+p[2]

def ajustar(im,tipo):
    y,x=np.indices(im.shape[:2])
    sel=(3*x+7*y)%11==0
    x,y,z=(x[sel]+.5)/im.shape[1],(y[sel]+.5)/im.shape[0],im[sel].astype(float)
    def coste(p,resultado=False):
        t=np.clip(distancia(tipo,p,x,y),0,1)
        m=np.column_stack((1-t,t))
        col=np.linalg.lstsq(m,z,rcond=None)[0]
        if resultado:return np.clip(np.rint(col),0,255).astype('uint8')
        return (m@col-z).ravel()
    if tipo=='radial':
        p0=[.5,.5,.65]
    else:
        eje=z[:,np.ptp(z,axis=0).argmax()]
        rango=np.ptp(eje)
        if rango<4:
            raise ValueError('Color prácticamente constante')
        t=(eje-eje.min())/rango
        interior=(t>.03)&(t<.97)
        m=np.column_stack((x,y,np.ones_like(y)))
        p0=np.linalg.lstsq(m[interior],t[interior],rcond=None)[0]
        if p0[0]<0:
            p0=-p0
            p0[2]+=1
    fit=least_squares(coste,p0,bounds=([-1,-1,.05],[2,2,3]) if tipo=='radial' else (-4,4))
    return fit.x,coste(fit.x,True)

def svg(tipo,p,col):
    if tipo=='radial':
        u,v,r=p
        atr=f'cx="{u}" cy="{v}" r="{r}"'
    else:
        u,v,d=p
        n=u*u+v*v
        atr=f'x1="{-u*d/n}" y1="{-v*d/n}" x2="{u*(1-d)/n}" y2="{v*(1-d)/n}"'
    stops=''.join(f'<stop offset="{i}" stop-color="#{bytes(c).hex()}"/>' for i,c in enumerate(col))
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128">'
            f'<defs><{tipo}Gradient id="g" {atr}>{stops}</{tipo}Gradient></defs>'
            '<rect width="128" height="128" fill="url(#g)"/></svg>')

def pintar(tipo,p,col,k=1):
    a=svg_to_bytes(svg_string=svg(tipo,p,col),zoom=k)
    return cv2.imdecode(np.frombuffer(a,np.uint8),1)[:,:,::-1]
