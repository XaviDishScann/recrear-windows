"""Consenso por carácter. Se conservan secuencias apoyadas por dos vistas.
No carga transcripciones, léxicos ni metadatos de la fuente documental.
"""
from pathlib import Path
import sys, unicodedata
from collections import Counter
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/'salida/recursos/metricas'))
from rapidfuzz.distance import Levenshtein

def alinear(a,b):
    v=['']*(len(a)*2+1)
    for tipo,i,j,p,q in Levenshtein.opcodes(a,b):
        if tipo in ('equal','replace'):v[2*i+1:2*j:2]=b[p:q]
        elif tipo=='insert':v[2*i]=b[p:q]
    return v

def consenso(vistas):
    textos=[unicodedata.normalize('NFC',s).strip() for s in vistas if s.strip()]
    if not textos:return ''
    if len(textos)<3:return textos[0]
    pivote=min(textos,key=lambda a:sum(Levenshtein.distance(a,b) for b in textos))
    alineadas=[alinear(pivote,s) for s in [pivote]+[x for x in textos if x!=pivote]+[pivote]*(textos.count(pivote)-1)]
    return ''.join(Counter(vals).most_common(1)[0][0] for vals in zip(*alineadas,strict=True))
