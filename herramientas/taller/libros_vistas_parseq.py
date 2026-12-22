"""Control de estabilidad por cambios geométricos leves. Nunca consulta diccionarios."""
from collections import defaultdict
from PIL import Image,ImageOps,ImageFilter
from libros_parseq import lote as parseq

def versiones(im):
    x=im.convert('RGB')
    w,h=x.size
    yield x.resize((192,48),Image.Resampling.LANCZOS)
    yield ImageOps.autocontrast(x,cutoff=1).filter(ImageFilter.UnsharpMask(radius=1.2,percent=80,threshold=3))
    yield ImageOps.expand(x,border=(max(1,round(.02*w)),max(1,round(.055*h))),fill=x.getpixel((0,0)))
    for signo in (-1.,1.):
        dx=min(.1*w,.18*h)*signo
        yield x.transform((w,h),Image.Transform.AFFINE,(1.,dx/h,-.5*dx,0.,1.,0.),
                          Image.Resampling.BICUBIC,fillcolor=x.getpixel((0,0)))
    yield x.convert('L').convert('RGB')
    yield x.resize((128,32),Image.Resampling.BILINEAR)

def combinar(base,resto):
    if not resto:return base
    votos=defaultdict(float)
    candidatos=[base]+resto
    for i,p in enumerate(candidatos):
        peso=p['minimo']**3*p['confianza']
        votos[p['texto']]+=peso*(1.8 if i==0 else 1.)
    mejor=max(votos,key=votos.get)
    if sum(t['texto']==mejor for t in candidatos)<2:mejor=base['texto']
    eleccion=max((t for t in candidatos if t['texto']==mejor),key=lambda t:t['minimo'])
    return dict(eleccion,vistas=candidatos,consenso=sum(t['texto']==mejor for t in candidatos))

def revisar(im,base):
    if not base.get('texto') or base.get('minimo',0)<.97:
        return combinar(base,parseq(list(versiones(im))))
    return base
