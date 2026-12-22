"""Segunda lectura local de palabras impresas, sin diccionario."""
import collections
import numpy as np
import cv2
from lectura import recortar

def panel(a):
    negro,papel=np.percentile(a,[2,95])
    gris=np.clip((a.astype('f')-negro)*255/max(papel-negro,1),0,255).astype('uint8')
    mascara=cv2.threshold(gris,0,255,cv2.THRESH_BINARY|cv2.THRESH_OTSU)[1]
    clara=cv2.addWeighted(gris,1.7,cv2.GaussianBlur(gris,(0,0),1.3),-.7,0)
    def marco(im,py,px):
        return cv2.copyMakeBorder(im,py,py,px,px,cv2.BORDER_CONSTANT,value=255)
    dy,dx=max(2,round(.11*a.shape[0])),max(3,round(.16*a.shape[0]))
    return [(recortar(a),1.),(marco(gris,dy,dx),1.),(recortar(gris),1.15),
            (marco(clara,dy,dx),1.12),(marco(mascara,dy,dx),1.),
            (marco(gris,dy*2,dx*2),1.),(marco(gris,dy,dx),.85),(marco(a,dy,dx),1.22)]


def inferir(modelo,letras,a):
    variantes=panel(a)
    anchos=[max(1,min(320,round(48*z.shape[1]*factor/z.shape[0]))) for z,factor in variantes]
    w=min(320,max(128,32*((max(anchos)+63)//32)))
    tensor=np.zeros((len(variantes),3,48,w),'f')
    for i,((z,_),ancho) in enumerate(zip(variantes,anchos)):
        tensor[i,:,:,:ancho]=cv2.resize(z,(ancho,48))/127.5-1.
    salida=modelo.run(None,{modelo.get_inputs()[0].name:tensor})[0]
    res=[]
    for m in salida:
        ids=m.argmax(1)
        activos=(ids!=0)&(ids!=np.r_[-1,ids[:-1]])
        texto=''.join(letras[t] for t in ids[activos])
        prob=m.max(1)
        p=prob[activos]
        res.append([texto,float(p.min(initial=1)),float(p.mean()) if len(p) else 0,
                    float(-np.log(np.maximum(1e-9,prob)).sum())])
    return res


def elegir(variantes,im):
    """Combina las ocho vistas y comprueba la cola de la puntuación con la línea base."""
    if not variantes:return ''
    votos=collections.defaultdict(float)
    for s,minimo,promedio,perdida in variantes:
        if s:votos[s]+=minimo*promedio/(1+perdida)
    if not votos:return ''
    s=max(votos,key=votos.get)
    if len(s)>1 and s.endswith(('.',',')):
        mascara=cv2.threshold(im,0,1,cv2.THRESH_BINARY_INV|cv2.THRESH_OTSU)[1]
        c=cv2.connectedComponentsWithStats(mascara)[2][1:]
        c=c[c[:,4]>=3]
        altos=c[c[:,3]>=.4*im.shape[0]]
        if len(altos)>=2:
            x,y,w,h,_=c[c[:,0].argmax()]
            altura=np.median(altos[:,3])
            b=np.median(altos[:,1]+altos[:,3])
            descenso=(y+h-b)/altura
            if x>max(altos[:,0]) and h<.6*altura and y>=b-.45*altura:
                if descenso>.08 and h>1.15*w and s[:-1]+',' in votos:
                    s=s[:-1]+','
                elif descenso<.02 and h<=1.1*w and s[:-1]+'.' in votos:
                    s=s[:-1]+'.'
    return s
