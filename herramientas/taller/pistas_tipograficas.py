"""Comparación local tras un empate. No interviene en el cálculo ni en la aceptación."""
import itertools,string
from functools import lru_cache
import numpy as np
from PIL import Image,ImageFont,ImageDraw
from galeria import _fuente,archivos

# Letras, números y signos que se pueden buscar en el documento original.
LETRAS=string.ascii_letters+string.digits+'áéíóúüñÁÉÍÓÚÜÑ¿?¡!@#$%&.,:;+-€£ÇçßŒœÆæøØ'

def _forma(f,c):
    x,y,r,b=f.getbbox(c,anchor='ls')
    if max(abs(x),abs(y),abs(r),abs(b))>360:return None
    # Fijar origen y línea base, conservar espacios laterales.
    im=Image.new('L',(288,240))
    ImageDraw.Draw(im).text((48,150),c,fill=255,font=f,anchor='ls')
    a=np.asarray(im,dtype=np.float32)/255.
    if not a.any():return None
    return a,float(f.getlength(c))

def _separacion(a,b):
    if a is None or b is None:return 0.
    x,y=a[0],b[0]
    return float(abs(x-y).sum()/max(1.,x.sum()+y.sum())+.25*abs(a[1]-b[1])/96)

@lru_cache(maxsize=12)
def _letras(rutas):
    candidatos=[_fuente(p) for p in rutas]
    fuentes=[ImageFont.truetype(str(ruta),96) for ruta,_,_ in candidatos]
    comunes=[c for c in LETRAS if all(ord(c) in mapa for _,_,mapa in candidatos)]
    datos=[]
    for c in comunes:
        figuras=[_forma(f,c) for f in fuentes]
        distancias=[_separacion(a,b) for a,b in itertools.combinations(figuras,2)]
        if distancias:datos.append((min(distancias),c))
    return sorted(datos,key=lambda k:-k[0])

def pista(opciones,textos,sistema=True):
    """Solo recomienda una letra si distingue a todas las finalistas cercanas entre sí."""
    if len(opciones)<2 or opciones[1][0]-opciones[0][0]>=.02:return ''
    cercanas=[n for err,n in opciones if err-opciones[0][0]<.02]
    if len(cercanas)>5:return 'Varias familias siguen empatadas. Comprueba la fuente declarada en el original.'
    try:
        elegidas=tuple(sorted(archivos(sistema)[n] for n in cercanas))
        candidatas=_letras(elegidas)
    except (OSError,ValueError,KeyError):
        return ''
    if not candidatas:return ''
    ya=set(''.join(textos))
    nuevas=[c for d,c in candidatas if d>=.08 and c not in ya]
    if nuevas:return 'Busca otro recorte con '+', '.join('«'+c+'»' for c in nuevas[:3])+'.'
    if not any(d>.0001 for d,_ in candidatas):
        return f'Los {len(candidatas)} signos comunes probados no separan todas las candidatas. Revisa la fuente declarada.'
    return 'Prueba un recorte más nítido o consulta la fuente declarada.'
