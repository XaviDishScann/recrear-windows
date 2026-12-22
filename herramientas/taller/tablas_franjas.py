"""Contar filas y columnas combinando geometría y probabilidades del detector."""
import numpy as np
from tablas_estructura import _bandas


def alternativas(y,eje):
    aj=[(3.,4. if eje else 3.,.25 if eje else 1.), (1.,1.25,1.),
        (.25,3.,.25),(1.,3.,.25),(10.,4.,.25),(5.,4.,1.)]
    franjas={}
    votos=[]
    for factor,maximo,peso in aj:
        z=y.copy()
        p=z[:,1:3]
        z[:,1:3]=factor*p/(1+(factor-1)*p)
        bordes,extra=_bandas(z,eje,premio_maximo=maximo,peso_hueco=peso)
        dim=max(0,len(bordes)-1)
        if dim:franjas.setdefault(dim,(bordes,extra))
        votos.append(dim)
    if len(franjas)<2:return []
    p=y[:,eje+1]
    if eje==1:p=np.maximum(p,.96*y[:,4])
    mascara=p>.02
    p=p[mascara].astype(float)
    if not p.size:return []
    u=y[mascara,6+eje]-.5*y[mascara,8+eje]
    v=y[mascara,6+eje]+.5*y[mascara,8+eje]
    respuestas=[]
    for n,(b,extra) in franjas.items():
        bordes=np.asarray(b)
        x=bordes[:-1,None]
        z=bordes[1:,None]
        anch=(z-x).ravel()
        inter=np.maximum(0.,np.minimum(z,v)-np.maximum(x,u))
        union=np.maximum(z,v)-np.minimum(x,u)
        iou=inter/np.maximum(union,.00001)
        soporte=(iou*p).max(axis=1)
        perdido=p*(1-iou.max(axis=0))
        fuera=p[iou.max(axis=0)<.55]
        dentro=p[iou.argmax(axis=1)]
        minimo=anch.min()
        med=np.median(anch)
        atributos=[eje,n,extra,minimo/med,anch.max()/med,anch.std()/med,b[0],b[-1],b[-1]-b[0],
                   votos.count(n),n==votos[0],max(votos)-min(votos),len(franjas),n-p.sum(),
                   soporte.mean(),soporte.min(),soporte.std(),perdido.mean(),perdido.max(),perdido.sum(),
                   fuera.max(initial=0.),fuera.sum(),dentro.min(),dentro.mean(),dentro.std()]
        atributos.extend(n-u for u in votos)
        for umbral in (.05,.1,.2,.3,.5,.7,.9):
            atributos.extend([int((p>=umbral).sum())-n,(soporte<umbral).sum(),(fuera>umbral).sum()])
        respuestas.append((n,b,extra,np.asarray(atributos,dtype='f')))
    return respuestas


def seleccionar(y,q,modelo):
    from tablas_acuerdo import decision
    nuevo=dict(q,suplidas=list(q['suplidas']))
    for eje,(dim,lim) in enumerate([('columnas','limites_x'),('filas','limites_y')]):
        opciones=alternativas(y,eje)
        if not opciones:continue
        x=np.asarray([v for n,b,s,v in opciones])
        z=decision(x,modelo)
        if z.max()-z[0]<modelo['umbral']:continue
        n,b,s,_=opciones[int(z.argmax())]
        if n==q[dim]:continue
        nuevo[dim]=n
        nuevo[lim]=b
        nuevo['suplidas'][eje]=s
        nuevo['combinadas']=[]
    return nuevo
