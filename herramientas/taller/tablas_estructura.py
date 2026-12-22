"""Detector de estructura para una tabla recortada, incluso sin bordes."""
from rutas import PROGRAMA, SALIDA
import hashlib
import math
import sys
import numpy as np
from PIL import Image

DIRECTORIO=SALIDA/'recursos/pub/modelos'
MODELO=PROGRAMA/'modelos/tinylens-small.onnx'
URL='https://huggingface.co/tinylens/table-structure-detector-small/resolve/ff738c2b8b7b129508b8bb902bdc214b7f683595/onnx/model_quantized.onnx'
SHA='203c75c9bd7559b7eae5104259318bd1552e0f9ea3917caeed0534c3cca66cd7'


def motor(hilos=3):
    if hashlib.sha256(MODELO.read_bytes()).hexdigest()!=SHA:
        raise ValueError('Huella del modelo incorrecta')
    deps=str(DIRECTORIO/'deps')
    if deps not in sys.path:sys.path.insert(0,deps)
    import openvino as ov
    opciones={'INFERENCE_NUM_THREADS':hilos,'NUM_STREAMS':'1','PERFORMANCE_HINT':'LATENCY'}
    return ov.Core().compile_model(str(MODELO),'CPU',opciones)


def detectar(sesion,imagen):
    """Devuelve probabilidades por etiqueta y cajas cx,cy,w,h en coordenadas relativas."""
    rgb=imagen.convert('RGB').resize((960,960),Image.Resampling.BILINEAR)
    x=np.ascontiguousarray(np.asarray(rgb).transpose(2,0,1)[None],dtype=np.float32)
    x/=255
    salida=sesion([x])
    y=np.concatenate([salida['scores'][0],salida['boxes'][0]],axis=1)
    if y.shape!=(300,10) or not np.isfinite(y).all():raise ValueError('Salida inválida')
    return y


def _dominio(y,eje):
    """Extremos de tabla a partir del contorno y los tramos ortogonales."""
    elegidas=y[y[:,2-eje]>.6]
    contorno=y[np.argmax(y[:,0])]
    if len(elegidas)<2:
        elegidas=contorno[None,:]
    centros=elegidas[:,6+eje]
    medios=elegidas[:,8+eje]*.5
    return max(0.,float(np.median(centros-medios))),min(1.,float(np.median(centros+medios)))


def _coste(hueco,escala):
    # Un hueco puede corresponder a una fila omitida. Un solape grande es
    # incompatible con una partición, incluso entre detecciones seguras.
    salto=abs(hueco)/(.12*escala+.001)
    return min(6.,salto**1.3*(1.25 if hueco<0 else .7))


def _bandas(y,eje,*,premio_maximo=1.25,peso_hueco=1.):
    """Cadena de intervalos compatibles. Las alternativas no se suman dos veces."""
    prob=y[:,1+eje]
    if eje==1:
        # Algunas cabeceras proyectadas aparecen exclusivamente en su clase.
        prob=np.maximum(prob,y[:,4]*.96)
    a,b=_dominio(y,eje)
    candidatos=[]
    for i in np.flatnonzero(prob>=.08):
        p=float(prob[i])
        c,h=float(y[i,6+eje]),float(y[i,8+eje])*.5
        u,v=max(0.,c-h),min(1.,c+h)
        if v-u<.002 or not a<c<b:continue
        premio=max(-3.,min(premio_maximo,math.log(p/max(1-p,1e-7))))
        candidatos.append((u,v,premio,p))
    if not candidatos:return [],0
    candidatos.sort()
    valores=[]
    anterior=[]
    fin=(-math.inf,-1)
    for i,(u,v,premio,_) in enumerate(candidatos):
        mejor=-peso_hueco*_coste(u-a,v-u)
        pre=-1
        for j in range(i-1,-1,-1):
            x,z,_,_=candidatos[j]
            ancho=min(v-u,z-x)
            if u-z<-.45*ancho:continue
            valor=valores[j]-peso_hueco*_coste(u-z,ancho)
            if valor>mejor:
                mejor,pre=valor,j
        valores.append(premio+mejor)
        anterior.append(pre)
        fin=max(fin,(valores[-1]-peso_hueco*_coste(b-v,v-u),i))
    cadena=[]
    i=fin[1]
    while i>=0:
        cadena.append(candidatos[i])
        i=anterior[i]
    cadena.reverse()
    # Solo completar huecos interiores con espaciado local que respalde el número.
    bandas=[]
    suplidas=0
    for j,(u,v,_,p) in enumerate(cadena):
        if j and u>cadena[j-1][1]+.002:
            z=cadena[j-1][1]
            hueco=u-z
            entorno=[t-s for s,t,_,_ in cadena[max(0,j-3):j+3]]
            med=float(np.median(entorno))
            if hueco>.53*med and hueco>.37*min(v-u,z-cadena[j-1][0]):
                # Las columnas suelen tener anchuras muy distintas. Para ellas
                # no se supone periodicidad salvo evidencia explícita.
                n=1
                if eje==1 and len(entorno)>=3 and 1.75<hueco/med<5.25:
                    if abs(round(hueco/med)-hueco/med)<.24 and np.std(entorno)<.22*med:
                        n=round(hueco/med)
                for k in range(n):
                    bandas.append((z+k*hueco/n,z+(k+1)*hueco/n))
                suplidas+=n
        bandas.append((u,v))
    bordes=[bandas[0][0]]+[(z+u)/2 for (_,z),(u,_) in zip(bandas,bandas[1:])]+[bandas[-1][1]]
    return bordes,suplidas


def _intervalo(bordes,centro,extension):
    """Intervalo contiguo de celdas que mejor explica una caja detectada."""
    inicio=centro-extension*.5
    fin=centro+extension*.5
    x,y=sorted((int(np.argmin(np.abs(bordes-inicio))),int(np.argmin(np.abs(bordes-fin)))))
    if x==y:
        x=max(0,min(len(bordes)-2,int(np.searchsorted(bordes,centro))-1))
        y=x+1
    inter=max(0.,min(fin,bordes[y])-max(inicio,bordes[x]))
    iou=inter/max(1e-7,extension+bordes[y]-bordes[x]-inter)
    return x,y,iou


def _combinar(y,xx,yy):
    """Asignar las regiones de combinación a posiciones sin intersección."""
    ax,ay=np.asarray(xx),np.asarray(yy)
    propuestas=[]
    for i in np.flatnonzero(np.maximum(y[:,4],y[:,5])>=.5):
        pr,pc,cx,cy,w,h=map(float,y[i,4:])
        f,g,qy=_intervalo(ay,cy,h)
        if pr>pc:
            c,d,qx=0,len(xx)-1,1.
        else:
            c,d,qx=_intervalo(ax,cx,w)
        if (g-f)*(d-c)<2 or min(qx,qy)<.36:continue
        propuestas.append((max(pr,pc)*math.sqrt(qx*qy),f,c,g,d))
    ocupadas=np.zeros((len(yy)-1,len(xx)-1),dtype=bool)
    validas=[]
    for _,f,c,g,d in sorted(propuestas,reverse=True):
        if ocupadas[f:g,c:d].any():continue
        ocupadas[f:g,c:d]=True
        validas.append([f,c,g,d])
    return sorted(validas)


def estructura(y):
    xx,sx=_bandas(y,0)
    yy,sy=_bandas(y,1)
    if len(xx)<2 or len(yy)<2:
        return dict(filas=0,columnas=0,combinadas=[],estado='sin_cuadricula')
    combinadas=_combinar(y,xx,yy)
    return dict(filas=len(yy)-1,columnas=len(xx)-1,combinadas=combinadas,
                limites_x=xx,limites_y=yy,suplidas=[sx,sy],estado='extraida')


def estructura_precisa(y):
    """Ajuste de bandas del detector Base. Evita que un solape borre filas completas.

    En ambas direcciones se refuerza la probabilidad relativa de detectar una
    franja. Se conserva la penalización espacial horizontal. Al apilar muchas
    filas cortas pesa más la confianza de cada franja que su espaciado.
    """
    z=y.copy()
    p=y[:,1:3]
    z[:,1:3]=3*p/(1+2*p)
    xx,sx=_bandas(z,0,premio_maximo=3.)
    yy,sy=_bandas(z,1,premio_maximo=4.,peso_hueco=.25)
    if len(xx)<2 or len(yy)<2:
        return dict(filas=0,columnas=0,combinadas=[],estado='sin_cuadricula')
    # Para combinaciones de pocas celdas exigir más evidencia antes de
    # eliminar bordes. Mantener la confianza inicial de tramos extensos
    # y de las cabeceras proyectadas.
    ax,ay=np.asarray(xx),np.asarray(yy)
    for i in np.flatnonzero(y[:,5]>=.08):
        p,cx,cy,w,h=map(float,y[i,5:])
        f,g,_=_intervalo(ay,cy,h)
        c,d,_=_intervalo(ax,cx,w)
        if (g-f)*(d-c)<=4:
            z[i,5]=.4*p/(1-.6*p)
    return dict(filas=len(yy)-1,columnas=len(xx)-1,combinadas=_combinar(z,xx,yy),
                limites_x=xx,limites_y=yy,suplidas=[sx,sy],estado='extraida')


def cuadricula(pred):
    """Representación de topología de GriTS, con extremos superiores exclusivos."""
    n,m=pred['filas'],pred['columnas']
    matriz=[[[0,0,1,1] for c in range(m)] for f in range(n)]
    for f,c,g,d in pred['combinadas']:
        assert 0<=f<g<=n and 0<=c<d<=m
        for i in range(f,g):
            for j in range(c,d):
                if matriz[i][j]!=[0,0,1,1]:raise ValueError('Combinaciones solapadas')
                matriz[i][j]=[c-j,f-i,d-j,g-i]
    return matriz


def extraer(imagen,sesion,*,precisa=False):
    """Tabla recortada RGB o gris a regiones de celda y combinaciones, sin OCR."""
    im=imagen if isinstance(imagen,Image.Image) else Image.fromarray(imagen)
    y=detectar(sesion,im)
    if precisa:
        from tablas_lector import estructura_final
        r=estructura_final(im,y)
    else:
        r=estructura(y)
    celdas=[]
    for i,fila in enumerate(cuadricula(r)):
        for j,(dx,dy,nx,ny) in enumerate(fila):
            if dx or dy:continue
            x,y=r['limites_x'],r['limites_y']
            caja=[round(x[j]*im.width),round(y[i]*im.height),round(x[j+nx]*im.width),round(y[i+ny]*im.height)]
            celdas.append(dict(fila=i,columna=j,filas=ny,columnas=nx,caja=caja))
    return dict(r,celdas=celdas)
