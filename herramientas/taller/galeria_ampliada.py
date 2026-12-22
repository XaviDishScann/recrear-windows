"""Banco de texto para las fuentes locales y Fontsource.

La primera firma compara la línea completa. La segunda distribuye las columnas
entre ancho e integral de tinta. Reduce la sensibilidad al espaciado sin usar
nombres de familia, diccionarios de palabras ni datos del documento.
"""
import cv2,numpy as np
from io import BytesIO
from functools import lru_cache
from PIL import ImageFont
import galeria as g

@lru_cache(maxsize=2700)
def _fuente(ruta):
    # Cargar desde memoria evita agotar los descriptores de archivo de Windows.
    return ImageFont.truetype(BytesIO(ruta.read_bytes()),73)

def _formas(firma):
    a,aspecto=firma
    h,w=a.shape
    energia=np.sum(a,axis=0,dtype='float64')
    energia=.7*energia/max(1.,energia.sum())+.3/w
    distribucion=np.cumsum(energia)-.5*energia
    x=np.interp((np.arange(120)+.5)/120,distribucion,np.arange(w))
    izq=x.astype(int)
    der=np.minimum(izq+1,w-1)
    delta=(x-izq).astype('float32')
    b=a[:,izq]*(1-delta)+a[:,der]*delta
    return cv2.convertScaleAbs(a,alpha=255),cv2.convertScaleAbs(b,alpha=255),aspecto

def _matriz(filas):
    a=np.stack(filas)
    return a.reshape(len(a),-1),a.sum(axis=(1,2),dtype='int32')

def _distancias(consulta,entrada):
    """Suma absoluta en enteros y ordenación por índice, sin truncar la galería."""
    a,total=entrada
    bruto,idx=cv2.batchDistance(consulta.reshape(1,-1),a,cv2.CV_32S,normType=cv2.NORM_L1,K=len(a))
    d=np.empty(len(a),dtype='float64')
    d[idx[0]]=bruto[0]
    return d/np.maximum(255,total+int(consulta.sum()))

class Banco:
    def __init__(self,textos,sistema='todas'):
        self.sistema=sistema
        self.textos=tuple(textos)
        self.nombres=[]
        filas=[[] for _ in self.textos]
        for n,p in g.archivos(sistema).items():
            try:
                f=_fuente(p)
                pistas=[_formas(g.firma(g.render(f,t))) for t in self.textos]
            except (OSError,ValueError,IndexError):continue
            self.nombres.append(n)
            for destino,datos in zip(filas,pistas,strict=True):destino.append(datos)
        self.datos=[]
        for fila in filas:
            a,b,c=zip(*fila,strict=True)
            self.datos.append((_matriz(a),_matriz(b),np.array(c)))
            fila.clear()
        self.indice={n:j for j,n in enumerate(self.nombres)}

    def comparar(self,muestras):
        scores=np.zeros(len(self.nombres))
        for (a,b,c),m in zip(self.datos,muestras,strict=True):
            x,y,z=_formas(m)
            directa=_distancias(x,a)
            integral=_distancias(y,b)
            error=np.maximum(directa,.6*directa+.4*integral)+.22*abs(c-z)
            scores=np.maximum(scores,error)
        return sorted(zip(scores.tolist(),self.nombres))

    def unica(self,muestras,candidatas):
        """Un solo recorte exige consistencia regional además del parecido global."""
        a=_formas(muestras[0])[0].astype('float32')
        matriz=self.datos[0][0][0]
        opciones=[]
        letras=set(map(ord,self.textos[0]))
        for previo,n in candidatas[:g._limite(candidatas,48)]:
            p=g.archivos(self.sistema)[n]
            if not letras.issubset(g._fuente(p)[2]):continue
            b=matriz[self.indice[n]].reshape(a.shape).astype('float32')
            # Un desplazamiento de un píxel en la firma puede deberse al redondeo del recorte.
            marco=cv2.copyMakeBorder(b,1,1,1,1,cv2.BORDER_CONSTANT)
            x,y=cv2.minMaxLoc(cv2.matchTemplate(marco,a,cv2.TM_CCORR))[3]
            b=marco[y:y+a.shape[0],x:x+a.shape[1]]
            tinta=(a+b).reshape(a.shape[0],8,-1).sum(axis=(0,2))
            delta=abs(a-b).reshape(a.shape[0],8,-1).sum(axis=(0,2))
            local=delta/np.maximum(tinta,.2*tinta.mean())
            regional=float(np.sort(local)[-2])
            opciones.append((max(previo,regional),n))
        return sorted(opciones)

    def buscar(self,imgs):
        if len(imgs)!=len(self.textos):raise ValueError('Falta la transcripción de un recorte')
        muestras=list(map(g.firma,imgs))
        candidatas=self.comparar(muestras)
        if len(imgs)==1:return self.unica(muestras,candidatas)
        q=g.refinar(imgs,self.textos,candidatas,muestras,self.sistema)
        if self.sistema in ('todas','autores','abiertas') and g.aceptar(q):
            from tipo_alternativas import proteger
            return proteger(imgs,self.textos,q,g.archivos(self.sistema))
        return q
