"""Verificar combinaciones con distribución de tinta, bordes y geometría del recorte."""
from pathlib import Path
import json
import math
import numpy as np
from tablas_estructura import _bandas,_intervalo

def ajustar_y(y,columna=3.,fila=1.2):
    b=y.copy()
    p=y[:,1:3]
    f=np.array([columna,fila],dtype='f')
    b[:,1:3]=p*f/(1-p+p*f)
    return b

def _indicios(imagen,xx,yy):
    import cv2
    gris=np.asarray(imagen.convert('L'))
    h,w=gris.shape
    if np.median(gris)<105:gris=255-gris
    blur=cv2.GaussianBlur(gris,(17,17),6)
    ink=(blur.astype('i')-gris>28)&(gris<214)
    ix=np.clip(np.rint(xx*w),0,w).astype('i')
    iy=np.clip(np.rint(yy*h),0,h).astype('i')
    def intervalos(pos):
        b=np.diff(pos)
        d=np.minimum(np.maximum(1,np.rint(.1*b)),np.maximum(0,(b-3)//2)).astype('i')
        return pos[:-1]+d,pos[1:]-d
    x1,x2=intervalos(ix)
    y1,y2=intervalos(iy)
    cum=cv2.integral(ink.astype('B'))
    def suma(y,x):return cum[np.ix_(y,x)]
    cantidad=suma(y2,x2)+suma(y1,x1)-suma(y1,x2)-suma(y2,x1)
    area=np.maximum(1,(y2-y1)[:,None]*(x2-x1))
    fraccion=cantidad/area
    def atributos(f,c,g,d):
        region=fraccion[f:g,c:d]
        relleno=region>.012
        lineas=[]
        cruzan=[]
        for limite in iy[f+1:g]:
            tira=ink[max(0,limite-2):limite+3,ix[c]:ix[d]]
            if tira.size:
                lineas.append(tira.mean(axis=1).max())
                cruzan.append(tira.mean(axis=1).min())
        for limite in ix[c+1:d]:
            tira=ink[iy[f]:iy[g],max(0,limite-2):limite+3]
            if tira.size:
                lineas.append(tira.mean(axis=0).max())
                cruzan.append(tira.mean(axis=0).min())
        r=np.sum(relleno)
        return [float(region.mean()),float(region.min()),float(region.max()),float(relleno.mean()),
                float(r==0),float(r==1),float(r==region.size),float(max(lineas,default=0)),
                float(min(cruzan,default=0)),float(max(cruzan,default=0))]
    return atributos

def candidatos(imagen,y,xx,yy):
    ax,ay=np.asarray(xx),np.asarray(yy)
    n,m=len(yy)-1,len(xx)-1
    maxcab=int(np.argmax(y[:,3]))
    cabecera=y[maxcab,7]+.5*y[maxcab,9] if y[maxcab,3]>.45 else 0
    aux=None
    for i in np.flatnonzero(np.maximum(y[:,4],y[:,5])>=.08):
        pr,pc,cx,cy,w,h=map(float,y[i,4:])
        f,g,qy=_intervalo(ay,cy,h)
        if pr>pc:
            c,d,qx=0,m,1.
        else:
            c,d,qx=_intervalo(ax,cx,w)
        if (g-f)*(d-c)<2 or min(qx,qy)<.30:continue
        a=max(pr,pc)
        logit=math.log(max(a,1e-6)/max(1.-a,1e-6))
        vertical=(g-f)>1
        x=[a,logit,pr,pc,pr>pc,pr*pc,c==0,f==0,g==n,d==m,vertical,d-c>1,cy<cabecera,
           cx,cy,w,h,math.log(g-f),math.log(d-c),math.log(n),math.log(m),qx,qy,
           math.log(max(n*m,1)),vertical and f==0,vertical and c==0,cy<cabecera and f>0]
        if aux is None:aux=_indicios(imagen,ax,ay)
        x.extend(aux(f,c,g,d))
        yield (f,c,g,d),np.asarray(x,dtype=float)

def proponer(imagen,y):
    b=ajustar_y(y)
    xx,sx=_bandas(b,0);yy,sy=_bandas(b,1)
    if len(xx)<2 or len(yy)<2:
        return dict(filas=0,columnas=0,combinadas=[],estado='sin_cuadricula'),[]
    q=dict(filas=len(yy)-1,columnas=len(xx)-1,combinadas=[],limites_x=xx,limites_y=yy,
           suplidas=[sx,sy],estado='extraida')
    return q,list(candidatos(imagen,y,xx,yy))

def resolver(q,filas,pesos,umbral=0.):
    if not filas:return q
    x,p=zip(*filas)
    scores=np.asarray(p)@np.asarray(pesos['w'])+float(pesos['b'])
    ocupadas=np.zeros((q['filas'],q['columnas']),dtype='B')
    aceptadas=[]
    for k,(f,c,g,d) in sorted(zip(scores,x),reverse=True):
        if k<umbral:break
        if ocupadas[f:g,c:d].any():continue
        ocupadas[f:g,c:d]=1
        aceptadas.append([f,c,g,d])
    return dict(q,combinadas=sorted(aceptadas))
