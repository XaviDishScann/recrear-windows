"""Orden alternativo para índices y láminas de un libro escaneado."""
import sys, re
from pathlib import Path
from statistics import median
BASE=Path(__file__).resolve().parents[2]/'salida/recursos/bhl'
sys.path.insert(0,str(BASE/'tesserocr'))
import tesserocr as ts

def candidato(t):
    ls=t.splitlines()
    return (len(t)<90 or sum(len(a)<16 for a in ls)>=20 or
            len(re.findall(r'\d+',t))>=35 or len(re.findall(r'(?:\s*\.){3,}',t))>=8)

def usar_filas(texto):
    return len(texto)>=90 and candidato(texto)

def palabras(img,idioma,modo):
    with ts.PyTessBaseAPI(path=str(BASE/'tessdata'),lang=idioma,psm=modo) as api:
        api.SetImage(img.convert('RGB'))
        texto=api.GetUTF8Text()
        v=[]
        for l in api.GetTSVText(0).splitlines():
            x=l.split('\t',11)
            if len(x)!=12 or x[0]!='5' or not x[11].strip():continue
            left,top,w,h=map(int,x[6:10])
            v.append([left,top,w,h,round(float(x[10]),1),x[11]])
        return v,texto

def lineas(palabras,altura):
    grupos=[]
    for p in sorted(palabras,key=lambda q:q[1]+.5*q[3]):
        centro=p[1]+p[3]*.5
        if not grupos or centro-grupos[-1][0]>.70*altura:
            grupos.append([centro,[p]])
        else:
            grupos[-1][1].append(p)
            grupos[-1][0]+=(centro-grupos[-1][0])/len(grupos[-1][1])
    return [' '.join(p[-1] for p in sorted(g)) for _,g in grupos]

def canal(v,w):
    centro=w*.5
    dist=min((sum(p[0]-8<x<p[0]+p[2]+8 for p in v)+abs(x-centro)/w,x)
             for x in range(int(w*.43),int(w*.57)+1,max(1,w//200)))
    return int(dist[0]),dist[1]

def dos_columnas(v,w):
    if not v:return False
    ocupacion,x=canal(v,w)
    if ocupacion>len(v)*.02:return False
    # Una columna de cifras al margen sigue perteneciendo a la misma fila.
    palabras=[p for p in v if len(p[-1])>=3 and any(a.isalpha() for a in p[-1])]
    a=sum(p[0]+p[2]*.5<x for p in palabras)
    return min(a,len(palabras)-a)>=max(6,len(palabras)*.16)

def ordenar(v,w,doble=False):
    if not v:return ''
    h=median([p[3] for p in v if len(p[-1])>2] or [p[3] for p in v])
    if doble:
        _,corte=canal(v,w)
        a,b=[p for p in v if p[0]+.5*p[2]<corte],[p for p in v if p[0]+.5*p[2]>=corte]
        return '\n'.join(lineas(a,h)+lineas(b,h))
    return '\n'.join(lineas(v,h))
