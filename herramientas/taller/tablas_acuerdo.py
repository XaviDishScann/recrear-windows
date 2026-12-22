"""Puntuar fusiones según el detector, la tinta y las regiones contiguas."""
import numpy as np

from tablas_consistencia import candidatos
from tablas_estructura import estructura_precisa


def _vecindad(filas):
    if not filas:return []
    regiones=np.asarray([span for span,_ in filas])
    prob=np.asarray([x[0] for _,x in filas])
    f,c,g,d=regiones.T
    salida=[]
    for span,x in filas:
        i,j,k,l=span
        alto=k-i
        ancho=l-j
        h=(f==i)&(g==k)
        v=(c==j)&(d==l)
        simil=(g-f==alto)&(d-c==ancho)
        toque=(f<k)&(g>i)&(c<l)&(d>j)
        anterior=h&(d==j)
        posterior=h&(c==l)
        encima=v&(g==i)
        debajo=v&(f==k)
        def mayor(ok):
            return prob[ok].max(initial=0.)
        tam=alto*ancho
        a=np.r_[x,alto,ancho,tam,i,j,k,l,prob.max(),(prob>=.5).sum(),
                mayor(toque&~(h&v)),mayor(anterior),mayor(posterior),mayor(encima),mayor(debajo),
                mayor(simil&(anterior|posterior)),mayor(simil&(encima|debajo)),
                mayor(h&~v),mayor(v&~h),mayor(simil&~toque),
                (h&(prob>.5)).sum(),(v&(prob>.5)).sum(),(simil&(prob>.5)).sum()]
        salida.append((span,a))
    return salida


def preparar(imagen,y):
    q=estructura_precisa(y)
    if q['filas']==0 or q['columnas']==0:return q,[]
    filas=list(candidatos(imagen,y,q['limites_x'],q['limites_y']))
    return q,_vecindad(filas)


def resolver(q,filas,pred,umbral):
    if not filas:return q
    ocupadas=np.zeros((q['filas'],q['columnas']),dtype='B')
    aceptadas=[]
    for k,(f,c,g,d) in sorted(zip(pred,[a[0] for a in filas],strict=True),reverse=True):
        if k<umbral:break
        if ocupadas[f:g,c:d].any():continue
        ocupadas[f:g,c:d]=1
        aceptadas.append([f,c,g,d])
    return dict(q,combinadas=sorted(aceptadas))


def decision(x,modelo):
    salida=np.full(len(x),modelo['sesgo'],dtype='d')
    for arbol in modelo['arboles']:
        for i,fila in enumerate(x):
            nodo=arbol[0]
            while isinstance(nodo,list):
                col,corte,a,b=nodo
                nodo=arbol[a if float(fila[col])<=corte else b]
            salida[i]+=nodo
    return salida


def aplicar(q,filas,modelo):
    if not filas:return q
    x=np.asarray([v for _,v in filas],dtype='f')
    referencia=x[:,1]-.91629073*((x[:,4]==0)&(x[:,39]<=4))
    peso=modelo['peso']
    z=peso*decision(x,modelo)+(1-peso)*referencia
    return resolver(q,filas,z,modelo['umbral'])
