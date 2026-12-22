"""PP-OCR local, prefijos CTC y redibujo sin diccionario de importes."""
from rutas import PROGRAMA
from galeria import firma,distancia,render
from PIL import Image, ImageFont
import onnxruntime as ort, cv2, numpy as np
from collections import defaultdict
import math,re
from functools import lru_cache

def prefijos(p,letras,k=7):
    haces={(): (1.,0.)}
    for fila in p:
        sig=defaultdict(lambda:[0.,0.])
        mejores=np.argpartition(fila,-k)[-k:]
        for t,(b,n) in haces.items():
            sig[t][0]+=(b+n)*fila[0]
            for j in mejores:
                if j==0 or fila[j]<.0001:continue
                if t and t[-1]==j:
                    sig[t][1]+=n*fila[j]
                    sig[t+(j,)][1]+=b*fila[j]
                else: sig[t+(j,)][1]+=(b+n)*fila[j]
        haces=dict(sorted(sig.items(),key=lambda t:-sum(t[1]))[:k])
    return [(''.join(letras[j] for j in s),float(sum(p))) for s,p in haces.items() if s and sum(p)>0]

def recortar(a):
    tinta=a<np.median(a)-65
    if not tinta.any():return a
    y,x=np.where(tinta)
    return cv2.copyMakeBorder(a[y.min():y.max()+1,x.min():x.max()+1],2,2,3,3,cv2.BORDER_CONSTANT,value=int(np.median(a)))

def verificar_signos(im,texto,opciones):
    """Comprobar la tinta débil bajo la línea base sin asumir el idioma."""
    if not re.fullmatch(r'[+-]?[0-9]+(?:[.,][0-9]+)+(?:[ :]*%)?',texto):
        return texto
    fondo=np.median(im)
    tinta=fondo-im.astype(float)
    ruido=1.4826*np.median(abs(tinta))
    cajas=cv2.connectedComponentsWithStats((tinta>70).astype('uint8'))[2][1:]
    altos=cajas[cajas[:,3]>=max(4,.65*cajas[:,3].max(initial=0))]
    if len(altos)<2:return texto
    base=int(np.median(altos[:,1]+altos[:,3]))
    alto=np.median(altos[:,3])
    signos=[i for i,c in enumerate(texto) if c in ',.']
    bajos=sorted((int(u),int(v+h),int(w)) for u,v,w,h,n in cajas
                 if h<=.55*alto and w<=.4*alto and base-1<=v+h<=base+.4*alto
                 and v>=base-.4*alto and u<max(altos[:,0]))
    if len(bajos)!=len(signos):return texto
    res=list(texto)
    for idx,(x,fin,w) in zip(signos,bajos):
        cola=tinta[base:base+2,max(x-1,0):x+w]
        if (texto[idx]=='.' and len(cola)==2 and
            np.min(cola.max(axis=1))>max(30,3.7*ruido) and np.sum(cola.clip(0))>85):
            res[idx]=','
    s=''.join(res)
    if s.endswith(':%') and s[:-2]+' %' in opciones:
        inicio=altos[:,0].max()
        puntos=[q for q in cajas if q[0]>bajos[-1][0] and q[0]<inicio and q[3]<.45*alto]
        if not puntos:s=s[:-2]+' %'
    return s

def contexto(im,texto,opciones):
    """Segunda lectura del campo numérico usando la línea base y el paso medido."""
    if re.fullmatch(r'[0A-Za-z]+-\d+',texto) and '0' in texto.split('-')[0]:
        texto=contrastar_cero(im,texto,opciones)
    if not re.fullmatch(r'[+-]?[0-9]+(?:[.,] ?[0-9]+)+(?:[ :]*%)?',texto):return texto
    tinta=float(np.median(im))-im.astype(float)
    ruido=1.4826*np.median(abs(tinta))
    alto_contraste=max(70,float(np.percentile(tinta,99.8)))
    umbral=np.clip(alto_contraste*.39,45,80)
    cajas=cv2.connectedComponentsWithStats((tinta>umbral).astype('uint8'))[2][1:]
    altos=cajas[cajas[:,3]>=max(4,.65*cajas[:,3].max(initial=0))]
    if len(altos)<2:return texto
    pie=altos[:,1]+altos[:,3]
    base=int(np.median(pie))
    regular=len(altos)>=sum(c.isdigit() for c in texto) and np.ptp(pie)<=1
    alto=np.median(altos[:,3])
    # Una serie de glifos equidistantes no respalda un espacio adicional.
    compacto=re.sub(r'(?<=[,.]) (?=\d)','',texto)
    if compacto!=texto and compacto in opciones:
        digitos=sum(c.isdigit() for c in texto)
        if len(altos)>=digitos>=4:
            centros=np.sort(altos[:,0]+altos[:,2]/2)[:digitos]
            pos=np.array([i for i,c in enumerate(compacto) if c.isdigit()])
            ajuste=np.polyfit(pos,centros,1)
            if np.max(abs(np.polyval(ajuste,pos)-centros))<.16*ajuste[0]:
                # La marca debe ocupar su propia columna, equidistante de
                # ambas cifras: los espacios auténticos desplazan esta marca.
                marcas=[x+w/2 for x,y,w,h,n in cajas if h<=.6*alto and w<.5*alto]
                lugares=[i for i,c in enumerate(compacto) if c in ',.']
                if (all(any(abs(x-np.polyval(ajuste,i))<.19*ajuste[0] for x in marcas) for i in lugares)
                    and columna_unica(im,compacto,ajuste[0])):
                    texto=compacto
    signos=[i for i,c in enumerate(texto) if c in ',.']
    # Comprobar las marcas cercanas a la base con varias segmentaciones.
    for u in (umbral,min(umbral,max(38,4.2*ruido)),umbral*1.24):
        cajas=cv2.connectedComponentsWithStats((tinta>u).astype('uint8'))[2][1:]
        bajos=sorted((int(x),int(y+h),int(w),int(h)) for x,y,w,h,n in cajas
                     if h<=.6*alto and w<=.43*alto and base-1<=y+h<=base+.46*alto
                     and y>=base-.41*alto and x<max(altos[:,0]) and x>min(altos[:,0]))
        if len(bajos)==len(signos):break
    if len(bajos)!=len(signos):return texto
    if np.mean(abs(altos[:,1]+altos[:,3]-base))>1:return texto
    res=list(texto)
    for i,(x,fin,w,h) in zip(signos,bajos):
        cola=tinta[base:base+2,max(x-1,0):x+w]
        if len(cola)<2:continue
        cola_v=cola.max(axis=1)
        if texto[i]=='.' and np.min(cola_v)>max(25,3.6*ruido) and np.sum(cola.clip(0))>.42*alto_contraste:
            res[i]=','
        if (regular and texto[i]==',' and fin<=base and max(cola_v)<.15*alto_contraste and
                 (texto[:i]+'.'+texto[i+1:]) in opciones):
            res[i]='.'
    return ''.join(res)

def contrastar_cero(im,texto,opciones):
    """Contrastar O frente a 0 solo con candidatos CTC y cifras bien separadas."""
    prefijo,sufijo=texto.split('-')
    tinta=np.median(im)-im.astype(float)
    cajas=cv2.connectedComponentsWithStats((tinta>70).astype('uint8'))[2][1:]
    altos=sorted((x,w,h) for x,y,w,h,n in cajas if h>=max(5,.75*cajas[:,3].max(initial=0)))
    if len(altos)!=len(prefijo)+len(sufijo):return texto
    # Si el guion se fundió con la cifra, su anchura deja de ser fiable.
    x0,w0,_=altos[len(prefijo)-1]
    x1=altos[len(prefijo)][0]
    if not any(x>=x0+w0 and x+w<=x1 and w>h for x,y,w,h,n in cajas):return texto
    anchos=[w for c,(_,w,h) in zip(sufijo,altos[len(prefijo):]) if c!='1']
    if len(anchos)<2:return texto
    cambios=list(texto)
    for i,c in enumerate(prefijo):
        if c!='0' or texto[:i]+'O'+texto[i+1:] not in opciones:continue
        _,w,h=altos[i]
        if w>=max(1.25*max(anchos),max(anchos)+2,.82*h):
            cambios[i]='O'
    return ''.join(cambios)

@lru_cache(maxsize=64)
def fija(nombre,tam,peso):
    p=PROGRAMA/f'fuentes/{nombre}/files/{nombre}-latin-{peso}-normal.woff2'
    return ImageFont.truetype(str(p),tam)

def columna_unica(im,t,paso):
    """Comprobar una fuente monoespaciada sobre el campo completo antes de unir."""
    if paso<4 or paso>32:return False
    tinta=np.maximum(np.median(im)-im.astype('float32'),0).astype('float32')
    energia=np.linalg.norm(tinta)
    if energia<1:return False
    for nombre in ['cousine','roboto-mono','noto-sans-mono','ibm-plex-mono']:
        for peso in (400,700):
            try:
                tam=round(paso*64/fija(nombre,64,peso).getlength('0'))
                for k in (tam,tam-1,tam+1):
                    f=fija(nombre,k,peso)
                    if abs(f.getlength('0')-paso)>.7:continue
                    muestra=(255-np.asarray(render(f,t))).astype('float32')
                    if not muestra.any():continue
                    yy,xx=np.where(muestra)
                    muestra=muestra[yy.min():yy.max()+1,xx.min():xx.max()+1]
                    if any(a>b for a,b in zip(muestra.shape,im.shape)):continue
                    cruce=cv2.matchTemplate(tinta,muestra,cv2.TM_CCORR).max()
                    if cruce>.92*energia*np.linalg.norm(muestra):return True
            except (ValueError,OSError,ZeroDivisionError):continue
    return False

def leer(modelo,letras,im,fuentes):
    return leer_detalle(modelo,letras,im,fuentes)[1:]

def leer_detalle(modelo,letras,im,fuentes):
    """Resultado CTC crudo, lectura del campo, redibujo y alternativas."""
    if im.size==0 or np.ptp(im)<18:return '','','',[]
    a=recortar(im)
    inp=np.zeros((1,3,48,320),'f')
    w=max(1,min(320,round(48*a.shape[1]/a.shape[0])))
    inp[0,:,:,:w]=cv2.resize(a,(w,48))/127.5-1
    m=modelo.run(None,{modelo.get_inputs()[0].name:inp})[0][0].astype(float)
    j=m.argmax(1)
    cruda=''.join(letras[k] for i,k in enumerate(j) if k and (not i or k!=j[i-1]))
    lista=prefijos(m,letras)
    if not lista:return cruda,cruda,cruda,[cruda]
    textos=[t for t,_ in lista]
    original=contexto(im,cruda,textos)
    if cruda not in textos:textos.append(cruda)
    try:objetivo=firma(Image.fromarray(a))
    except ValueError:return cruda,original,original,textos
    opciones=[]
    for t,p in lista:
        if not t.strip():continue
        try:d=min(distancia(objetivo,patron(f,t)) for f in fuentes)
        except ValueError:continue
        opciones.append((d-.015*math.log(p+1e-20),t,d))
    eleccion=original
    # Cuatro tipos de referencia son insuficientes para reemplazar una
    # lectura por la mera cercanía relativa. Exigir acuerdo visual fuerte.
    if opciones and original==cruda and not re.fullmatch(r'[+-]?[0-9]+(?:[.,][0-9]+)*(?:[ :]*%)?',original):
        _,mejor,error=min(opciones)
        previo=min((q[2] for q in opciones if q[1]==original),default=0)
        if error<.14 and previo-error>.10:
            eleccion=mejor
    return cruda,original,verificar_signos(im,eleccion,textos),textos

@lru_cache(maxsize=4096)
def patron(f,t):return firma(render(f,t))

def motor():
    mod=PROGRAMA/'modelos'
    dic=['']+(mod/'latin_dict.txt').read_text(encoding='utf8').splitlines()+[' ']
    op=ort.SessionOptions()
    op.intra_op_num_threads=2
    m=ort.InferenceSession(str(mod/'latin_rec.onnx'),op,providers=['CPUExecutionProvider'])
    fuentes=[ImageFont.truetype(str(PROGRAMA/f'fuentes/{n}/files/{n}-latin-400-normal.woff2'),18) for n in ['arimo','tinos','lato','cousine']]
    return m,dic,fuentes
