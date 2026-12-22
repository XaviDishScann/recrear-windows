"""Ordena familias por similitud de dos transcripciones. Nunca identifica por nombre del archivo."""
import numpy as np,cv2,json,sys,os
from functools import lru_cache
from tempfile import TemporaryDirectory
from xml.sax.saxutils import quoteattr,escape
from PIL import Image,ImageDraw,ImageFont
from pathlib import Path
from rutas import PROGRAMA, ROOT

@lru_cache(maxsize=1)
def _temporales():
    return TemporaryDirectory(prefix='recrear-fuentes-')

@lru_cache(maxsize=3000)
def _descomprimir(archivo,marca,rapido=False):
    """Una sola conversión WOFF2 por archivo y proceso, sin almacenar imágenes del usuario."""
    from fontTools.ttLib import TTFont
    if archivo.suffix.lower()=='.pfb':
        from fontTools.t1Lib import T1Font
        from fontTools.agl import toUnicode
        cara=T1Font(str(archivo))
        codigos=(toUnicode(k) for k in cara['CharStrings'])
        return archivo,ImageFont.truetype(str(archivo),24).getname()[0],frozenset(
            ord(k) for k in codigos if len(k)==1)
    if rapido and archivo.suffix.lower()=='.woff2' and sys.platform=='win32':
        from tempfile import NamedTemporaryFile
        from fuentes_dwrite import descomprimir
        try:
            sfnt=descomprimir(archivo.read_bytes())
            with NamedTemporaryFile(dir=_temporales().name,suffix='.ttf',delete=False) as temp:
                ruta=Path(temp.name)
                temp.write(sfnt)
            with TTFont(ruta,recalcTimestamp=False) as f:
                letras=frozenset(k for k in f.getBestCmap() or {} if k<65536)
                return ruta,f['name'].getBestFamilyName(),letras
        except (OSError,ValueError,AttributeError):pass
    with TTFont(archivo,recalcTimestamp=False) as f:
        ruta=archivo
        if f.flavor:
            from tempfile import NamedTemporaryFile
            with NamedTemporaryFile(dir=_temporales().name,suffix='.ttf',delete=False) as temp:
                ruta=Path(temp.name)
                f.flavor=None
                f.save(temp)
        letras=frozenset(k for k in f.getBestCmap() or {} if k<65536)
        return ruta,f['name'].getBestFamilyName(),letras

def _fuente(archivo):
    return _descomprimir(archivo,archivo.stat().st_mtime_ns,True)
def firma(im):
    gris=np.asarray(im.convert('L'))
    fondo=np.median(np.r_[gris[0],gris[-1],gris[:,0],gris[:,-1]])
    tinta=np.abs(gris.astype('f')-fondo)
    m=np.percentile(tinta,99.5)
    if m<18:raise ValueError('Contraste insuficiente')
    tinta=np.clip(tinta/m,0,1)
    y,x=np.where(tinta>.35)
    a=tinta[y.min():y.max()+1,x.min():x.max()+1]
    return cv2.GaussianBlur(cv2.resize(a,(240,44),interpolation=cv2.INTER_AREA),(7,7),1.15),np.log(a.shape[1]/a.shape[0])

def render(f,texto):
    from fuentes_compatibles import pintar_seguro
    return pintar_seguro(_render,f,texto)

def _render(f,texto):
    x,y,r,b=f.getbbox(texto)
    if (r-x)*(b-y)>4000000 or (r-x)*(b-y)<=0: raise ValueError('Tamaño no válido')
    im=Image.new('L',(r-x+10,b-y+10),255)
    ImageDraw.Draw(im).text((5-x,5-y),texto,fill=0,font=f)
    return im

def distancia(a,b):
    # Distancia relativa de tinta más una penalización suave por deformar el aspecto.
    return float(np.sum(abs(a[0]-b[0]))/max(1,np.sum(a[0]+b[0]))+.22*abs(a[1]-b[1]))

def comparar(muestras,fuentes,excluir=()):
    respuestas=[]
    for familia,pares in fuentes.items():
        if familia in excluir: continue
        d=[distancia(x,y) for x,y in zip(muestras,pares,strict=True)]
        respuestas.append((max(d),familia))
    return sorted(respuestas)

@lru_cache(maxsize=5)
def archivos(sistema=False):
    if sistema=='autores':
        # La galería ampliada es optativa y su índice se mantiene fuera del paquete.
        # Se copia el índice base para no modificar las sesiones en curso.
        import re,hashlib
        indice=archivos('todas').copy()
        base=ROOT/'salida'/'catalogo-fuentes'/'autores'
        lista=base/'indice.json'
        if lista.is_file():
            for item in json.loads(lista.read_text(encoding='utf8')):
                if not re.fullmatch('[a-z0-9]{1,90}',item['id']):continue
                if item['archivo'] not in ('normal.ttf','normal.otf','normal.pfb'):continue
                ruta=base/item['id']/item['archivo']
                aviso=ruta.parent/'LICENSE'
                if not ruta.is_file() or not aviso.is_file():continue
                if hashlib.sha256(aviso.read_bytes()).hexdigest()!=item['sha256_licencia']:continue
                if hashlib.sha256(ruta.read_bytes()).hexdigest()!=item['sha256']:continue
                familia=ImageFont.truetype(str(ruta),18).getname()[0]
                if familia==item['family']:indice.setdefault(familia.lower(),ruta)
        return indice
    indice={json.loads((p.parent.parent/'metadata.json').read_text(encoding='utf8'))['family'].lower():p
            for p in sorted((PROGRAMA/'fuentes').glob('*/files/*-latin-400-normal.woff2'))}
    if sistema in (True,'todas') and 'WINDIR' in os.environ:
        carpeta=Path(os.environ['WINDIR'])/'Fonts'
        for p in sorted(carpeta.iterdir()):
            if p.suffix.lower() not in ('.otf','.ttf') or not p.is_file():continue
            try:
                familia,estilo=ImageFont.truetype(str(p),18).getname()
                if estilo.lower() not in ('regular','normal','roman','book'):continue
                if any(t in familia.lower() for t in ('symbol','emoji','wingdings','webdings','icons','assets')):continue
                indice.setdefault(familia.lower(),p)
            except (OSError,ValueError,TypeError):continue
    if sistema in ('todas','abiertas'):
        # El índice se crea fuera de la aplicación. El taller funciona sin red.
        import re,hashlib
        base=ROOT/'salida'/'catalogo-fuentes'/'abiertas'
        lista=base/'indice.json'
        if lista.is_file():
            for item in json.loads(lista.read_text(encoding='utf8')):
                slug=item['id']
                if not re.fullmatch(r'[a-z0-9][a-z0-9-]{0,90}',slug):continue
                nombre=item['family'].lower()
                if nombre in indice:continue
                ruta=base/slug/'normal.woff2'
                if not ruta.is_file() or not (ruta.parent/'LICENSE').is_file():continue
                if hashlib.sha256(ruta.read_bytes()).hexdigest()!=item['sha256']:continue
                indice[nombre]=ruta
    return indice

def banco(textos,sistema=False):
    fuentes={}
    for familia,archivo in archivos(sistema).items():
        try:
            f=ImageFont.truetype(str(archivo),73)
            fuentes[familia]=[firma(render(f,t)) for t in textos]
        except (OSError,ValueError):continue
    return fuentes

def altura(im):
    a=np.asarray(im.convert('L')).astype(float)
    fondo=np.median(np.r_[a[0],a[-1],a[:,0],a[:,-1]])
    y=np.where(abs(a-fondo)>.4*np.percentile(abs(a-fondo),99.5))[0]
    return int(np.ptp(y))+1

def con_kerning(archivo,familia,t,px):
    if archivo.suffix.lower()=='.pfb':raise ValueError('Type 1 requiere FreeType')
    from resvg_py import svg_to_bytes
    w=min(9000,int((len(t)+3)*px*1.12))
    h=int(px*2.3)
    css=quoteattr("'"+familia.replace("'","\\'")+"'")
    svg=(f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}">'
         f'<text x="{px}" y="{int(px*1.5)}" font-size="{px}" font-family={css}>{escape(t)}</text></svg>')
    datos=svg_to_bytes(svg_string=svg,font_files=[str(archivo)],skip_system_fonts=True)
    a=cv2.imdecode(np.frombuffer(datos,np.uint8),cv2.IMREAD_UNCHANGED)
    if a.ndim!=3 or a.shape[2]!=4:raise ValueError('Render sin transparencia')
    img=a[:,:,3]
    x,y,dx,dy=cv2.boundingRect(img)
    if not dx or not dy or min(x,y)==0 or x+dx>=w or y+dy>=h:raise ValueError('Texto cortado')
    return Image.fromarray(cv2.copyMakeBorder(img[y:y+dy,x:x+dx],4,4,4,4,cv2.BORDER_CONSTANT))

def _tinta(im):
    g=np.asarray(im.convert('L'))
    fondo=np.median(np.r_[g[0],g[-1],g[:,0],g[:,-1]])
    a=g.astype('float32')-np.float32(fondo)
    # Conservar el signo durante el filtrado. El valor absoluto daría peso
    # positivo tanto a los halos claros de JPEG como a los oscuros.
    if -a.min()>a.max():a=-a
    contraste=float(a.max())
    if contraste<18:raise ValueError('Contraste insuficiente')
    x,y,w,h=cv2.boundingRect(np.uint8(a>.38*contraste))
    if min(w,h)<1:raise ValueError('Sin tinta')
    a=cv2.GaussianBlur(a,(5,5),.82)
    np.maximum(a,0,out=a)
    borde=3
    a=cv2.copyMakeBorder(a,borde,borde,borde,borde,cv2.BORDER_CONSTANT)
    return a[y:y+h+2*borde,x:x+w+2*borde].copy()

def _natural(a,b):
    """Distancia angular entre píxeles de tinta sin forzar ancho ni alto."""
    if abs(a.shape[1]-b.shape[1])>5 or abs(a.shape[0]-b.shape[0])>4:return 1.
    arriba=cv2.copyMakeBorder(a,5,5,5,5,cv2.BORDER_CONSTANT)
    cc=cv2.minMaxLoc(cv2.matchTemplate(arriba,b,cv2.TM_CCORR))[1]
    factor=cv2.norm(a)*cv2.norm(b)
    return float(np.sqrt(max(0.,1.-(cc/factor)**2))) if factor else 1.

def _plantilla(ruta,familia,t,px,pares):
    if pares:img=con_kerning(ruta,familia,t,px)
    else:img=render(ImageFont.truetype(str(ruta),px),t)
    return _tinta(img)

@lru_cache(maxsize=480)
def _medida(ruta,familia,t,pares):
    # No retener las imágenes de referencia. La medida solo necesita dos enteros.
    h,w=_plantilla(ruta,familia,t,40,pares).shape
    return h-6,w-6

def _ajustar(tinta,t,ruta,familia,pares):
    h,w=_medida(ruta,familia,t,pares)
    # El ancho integra más muestras que la altura en líneas completas.
    ancho=(tinta.shape[1]-6)/w
    alto=(tinta.shape[0]-6)/h
    cuerpo=round(40*(ancho if len(t)>=4 else alto))
    if not 7<=cuerpo<=182:return 1.
    d=1.
    for px in [cuerpo,cuerpo-1,cuerpo+1,cuerpo-2,cuerpo+2]:
        b=_plantilla(ruta,familia,t,px,pares)
        d=min(d,_natural(tinta,b))
        if d<.1:break
        if pares and (len(t)>=5 and (d>.36 or abs(px-cuerpo)>=1)):break
    return d

def aceptar(opciones):
    return len(opciones)>=2 and opciones[0][0]<=.12 and opciones[1][0]-opciones[0][0]>=.02

def _limite(candidatas,k):
    """Ningún empate de la preselección se resuelve por orden alfabético."""
    if k>=len(candidatas):return len(candidatas)
    borde=candidatas[k-1][0]
    while k<len(candidatas) and candidatas[k][0]-borde<1e-6:
        k+=1
    return k

def refinar_previo(imgs,textos,candidatas,muestras=None,sistema=False):
    """Estimar el cuerpo por la altura real y contrastar también con modelado de pares."""
    from fontTools.ttLib import TTFont
    muestras=muestras or [firma(im) for im in imgs]
    altos=[altura(im) for im in imgs]
    puntuaciones=[]
    with TemporaryDirectory(prefix='recrear-tipografia-') as d:
        for i,(previo,n) in enumerate(candidatas[:_limite(candidatas,12)]):
            archivo=archivos(sistema)[n]
            with TTFont(archivo) as f:
                if not set(map(ord,''.join(textos))).issubset(f.getBestCmap() or {}):continue
                ruta=archivo
                if f.flavor:
                    ruta=Path(d)/f'{i}.ttf'
                    f.flavor=None
                    f.save(ruta)
                familia=f['name'].getBestFamilyName()
                if not familia:continue
            por_motor=[]
            for usar_pares in [False,True]:
                def pintar(t,px):
                    if usar_pares:return con_kerning(ruta,familia,t,px)
                    return render(ImageFont.truetype(str(ruta),px),t)
                try:
                    errores=[]
                    for t,h,m in zip(textos,altos,muestras,strict=True):
                        referencia=pintar(t,64)
                        cuerpo=round(64*h/altura(referencia))
                        opciones=[distancia(m,firma(referencia))]
                        for px in range(max(8,cuerpo-2),min(180,cuerpo+2)+1):
                            opciones.append(distancia(m,firma(pintar(t,px))))
                        errores.append(min(opciones))
                    por_motor.append(max(errores))
                except ValueError:continue
            puntuaciones.append((min([previo]+por_motor),n))
    return sorted(puntuaciones)

def refinar_confirmacion(imgs,textos,candidatas,muestras=None,sistema=False,*,conservar_empates=False):
    """Comparar ambas líneas a su escala real. La misma cara y motor deben explicar ambas."""
    lineas=[(_tinta(im),t) for im,t in zip(imgs,textos,strict=True)]
    letras=set(map(ord,''.join(textos)))
    scores=[]
    corto=_limite(candidatas,12) if conservar_empates else 12
    largo=_limite(candidatas,64) if conservar_empates else 64
    for indice,(previo,n) in enumerate(candidatas[:largo]):
        # Una mala preselección por el dibujo a 73 px no debe descartar
        # definitivamente una familia. Ampliar solo si ninguna explica la imagen.
        if indice==corto and scores and min(scores)[0]<=.12:
            break
        ruta,familia,cmap=_fuente(archivos(sistema)[n])
        if not familia or not letras.issubset(cmap):continue
        d=previo
        for pares in [False,True]:
            peor=0.
            try:
                for tinta,t in lineas:
                    peor=max(peor,_ajustar(tinta,t,ruta,familia,pares))
                    if peor>=d:break
                d=min(d,peor)
            except (OSError,ValueError):continue
            if d<.04:break
        scores.append((d,n))
    scores.sort()
    if scores and scores[0][0]>.12:
        # Otros rasterizadores pueden alterar anchos y alturas de manera
        # independiente. Conservar el ajuste por altura del taller original.
        tope=_limite(scores,4) if conservar_empates else 4
        previas=refinar_previo(imgs,textos,scores[:tope],muestras,sistema)
        ajustes={n:d for d,n in previas}
        return sorted((ajustes.get(n,d),n) for d,n in scores)
    return scores

def _mejor_linea(a,t,ruta,familia,pares):
    """Evitar perder un cuerpo vecino por los redondeos del ancho de tinta."""
    h,w=_medida(ruta,familia,t,pares)
    ancho=(a.shape[1]-6)/w
    alto=(a.shape[0]-6)/h
    z=round(40*(ancho if len(t)>=4 else alto))
    if not 7<=z<=182:raise ValueError('Cuerpo fuera del intervalo')
    mejor=1.
    elegido=None
    for px in [z,z-1,z+1]:
        b=_plantilla(ruta,familia,t,px,pares)
        d=_natural(a,b)
        if d<mejor:mejor,elegido=d,b
        if d<.1:break
    return mejor,elegido

def _plantillas_alineadas(lineas,n,sistema,solo_pares=False):
    ruta,familia,_=_fuente(archivos(sistema)[n])
    dmin=1.
    elegidas=[]
    for pares in ([True] if solo_pares else [False,True]):
        try:
            error=0.
            elegidas_motor=[]
            for a,t in lineas:
                d,b=_mejor_linea(a,t,ruta,familia,pares)
                error=max(error,d)
                if error>.18 or b is None:break
                ap=cv2.copyMakeBorder(a,5,5,5,5,cv2.BORDER_CONSTANT)
                mapa=cv2.matchTemplate(ap,b,cv2.TM_CCORR)
                x,y=cv2.minMaxLoc(mapa)[3]
                pred=np.zeros_like(ap)
                pred[y:y+b.shape[0],x:x+b.shape[1]]=b
                # Normalizar brillo con todos los píxeles, antes del recorte local.
                pred*=np.sum(pred*ap)/max(1.,np.sum(pred*pred))
                elegidas_motor.append((ap,pred))
            if len(elegidas_motor)==len(lineas) and error<dmin:
                dmin,elegidas=error,elegidas_motor
        except (OSError,ValueError):continue
    return dmin,elegidas

def _zonas_distintivas(lineas,q,sistema):
    """Comparación adicional solo donde las grafías difieren de manera observable.

    El área se elige por desacuerdo entre plantillas, sin el error de la muestra.
    Se exige que la ganadora cumpla los mismos límites globales y locales.
    """
    cerca=[n for d,n in q if d-q[0][0]<.02]
    if len(cerca)<2 or len(cerca)>6:return q
    opciones=[_plantillas_alineadas(lineas,n,sistema) for n in cerca]
    if any(d>.12 or not par for d,par in opciones):return q
    puntos=[]
    muestras=[]
    for j in range(len(lineas)):
        a=opciones[0][1][j][0]
        plantillas=np.stack([o[1][j][1] for o in opciones])
        amplitud=np.ptp(plantillas,axis=0)
        umbral=max(6.,.035*float(a.max()),float(amplitud.max())*.25)
        mask=amplitud>=umbral
        if mask.sum()>=12:
            puntos.append(plantillas[:,mask]-a[mask])
            muestras.append(a[mask])
    if not puntos:return q
    error=np.concatenate(puntos,axis=1)
    # Normalización por la energía local común de la tinta.
    ref=np.concatenate(muestras)
    if len(ref)<20:return q
    locales=np.linalg.norm(error,axis=1)/max(1.,float(np.linalg.norm(ref)))
    puntajes={n:max(float(s),o[0]) for n,s,o in zip(cerca,locales,opciones)}
    ajustadas=sorted((max(d,puntajes.get(n,0.)),n) for d,n in q)
    if not aceptar(ajustadas) or ajustadas[0][1] not in cerca:return q
    if ajustadas[0][1]!=q[0][1] and q[1][0]-q[0][0]>=1e-6:return q
    return ajustadas

def revisar(imgs,textos,opciones,sistema=False):
    if not opciones or aceptar(opciones):return opciones
    lineas=[(_tinta(im),t) for im,t in zip(imgs,textos,strict=True)]
    q=opciones
    if q[0][0]>.12:
        nuevos=[]
        for d,n in q:
            ds,_=_plantillas_alineadas(lineas,n,sistema,solo_pares=True)
            nuevos.append((min(d,ds),n))
        q=sorted(nuevos)
    if q[0][0]<=.12 and not aceptar(q):
        return _zonas_distintivas(lineas,q,sistema)
    return q

def refinar(imgs,textos,candidatas,muestras=None,sistema=False):
    q=refinar_confirmacion(imgs,textos,candidatas,muestras,sistema,conservar_empates=True)
    return revisar(imgs,textos,q,sistema)
