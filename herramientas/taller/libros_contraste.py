"""Comprobación por dos redes y vistas geométricas en casos dudosos.
Conserva las salidas originales. No necesita listas de palabras.
"""
from collections import defaultdict
import libros_parseq as base
import libros_vistas_parseq as vistas
import libros_clip as clip
import re

def comparar(im,primera,segunda):
    """Los candidatos solo pueden venir de los píxeles procesados."""
    if 'visual' not in segunda:return primera
    def clave(s):
        return re.sub('[^a-z0-9]','',s.lower()) or s
    if primera['texto']==segunda['texto'] and min(primera['minimo'],segunda['minimo'])>.7:
        return dict(texto=primera['texto'],coinciden=True,minimo=min(primera['minimo'],segunda['minimo']))
    distintas=clave(primera['texto'])!=clave(segunda['texto'])
    muy_dudosa=max(primera['minimo'],segunda['minimo'])<.75
    extra=[]
    if distintas or muy_dudosa:
        adicionales=list(vistas.versiones(im))
        extra=clip.leer([adicionales[i] for i in (1,3,4)])
    puntaje=defaultdict(float)
    literales=defaultdict(float)
    def aportar(t,peso):
        if not t.get('texto'):return
        v=t['texto']
        calidad=(.08+t['minimo']**2)*t['confianza']**3*peso
        puntaje[clave(v)]+=calidad
        literales[v]+=calidad
    for i,t in enumerate(primera.get('vistas',[primera])):
        aportar(t,.35 if i else 1)
    for i,t in enumerate([segunda]+extra):
        aportar(t,1.5 if i==0 else .75)
        aportar(t['visual'],.45 if i==0 else .22)
    if not puntaje:return dict(texto='',coinciden=False)
    grupo=max(puntaje,key=puntaje.get)
    texto=max((s for s in literales if clave(s)==grupo),key=literales.get)
    otras=sorted((s for s in literales if s!=texto),key=lambda k:-literales[k])
    return dict(texto=texto,otras=otras[:3],coinciden=primera['texto']==segunda['texto'],extra=extra)

def reconocer(im):
    p=base.reconocer(im)
    return comparar(im,vistas.revisar(im,p),clip.revisar(im,p))
