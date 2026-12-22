"""Detección visual sin expresiones específicas del documento. El modelo no obtiene preguntas."""
from functools import lru_cache
from pathlib import Path
import re, sys, hashlib
import numpy as np
from PIL import Image
from lectura_pdf import limpiar
import pymupdf

DIR=Path(__file__).resolve().parents[2]/'salida/recursos'
MODELO=DIR/'olm/modelos/document-layout-detector-base.onnx'
SHA='75d7605a0b25c2494a2991c865509dc7f5310d6412432ada6ce921851e185611'
URL='https://huggingface.co/tinylens/document-layout-detector-base/resolve/f1f05fcb28242995caf38a4d085b2d549d121016/onnx/model_quantized.onnx'

@lru_cache(maxsize=1)
def cargar():
    if hashlib.sha256(MODELO.read_bytes()).hexdigest()!=SHA:raise ValueError("Modelo de márgenes incorrecto.")
    deps=str(DIR/'pub/modelos/deps')
    if deps not in sys.path:sys.path.insert(0,deps)
    import openvino as ov
    return ov.Core().compile_model(str(MODELO),'CPU',{'INFERENCE_NUM_THREADS':2,'NUM_STREAMS':'1','PERFORMANCE_HINT':'LATENCY'})

def detectar(p):
    sesión=cargar()
    alto,ancho=p.rect.height,p.rect.width
    s=1350/max(alto,ancho)
    img=p.get_pixmap(matrix=pymupdf.Matrix(s,s),alpha=False,colorspace=pymupdf.csRGB)
    rgb=Image.frombytes('RGB',(img.width,img.height),img.samples).resize((960,960),Image.Resampling.BILINEAR)
    entrada=np.asarray(rgb,dtype='f').transpose(2,0,1)[None]/255.
    r=sesión([entrada])
    areas=[]
    for score,caja in zip(r['scores'][0],r['boxes'][0]):
        k=int(np.argmax(score))
        if k not in (4,5) or score[k]<.15:continue
        x,y,w,h=map(float,caja)
        if not (y<.20 or y>.80 or x<.10 or x>.90):continue
        rect=pymupdf.Rect(ancho*(x-.5*w),alto*(y-.5*h),ancho*(x+.5*w),alto*(y+.5*h))
        rect=rect*p.derotation_matrix
        areas.append(dict(clase=k,conf=float(score[k]),caja=list(rect)))
    return areas

def margenes(p,areas):
    zonas=[pymupdf.Rect(q['caja']) for q in areas if q['conf']>=.32]
    textos=[]
    if not zonas:return []
    for bloque in p.get_text("dict",flags=pymupdf.TEXTFLAGS_DICT & ~pymupdf.TEXT_PRESERVE_IMAGES)['blocks']:
        for linea in bloque.get("lines",[]):
            r=pymupdf.Rect(linea['bbox'])
            if any((z & r).get_area()>=.5*max(1,r.get_area()) for z in zonas):
                t=''.join(q['text'] for q in linea['spans']).strip()
                if t:textos.append(t)
    return textos

def sin_margenes(s,textos):
    # Una frase repetida dentro del cuerpo no justifica eliminarla en bloque.
    for t in sorted(textos,key=len,reverse=True):
        plano=limpiar(t)
        if not plano:continue
        patron=re.compile(r'(?<!\w)'+r'\s+'.join(re.escape(q) for q in plano.split())+r'(?!\w)')
        candidatos=list(patron.finditer(s))
        if not candidatos:continue
        m=min(candidatos,key=lambda m:min(m.start(),len(s)-m.end()))
        if len(plano)<6:
            if (s[:m.start()].rsplit('\n',1)[-1].strip() or s[m.end():].split('\n',1)[0].strip()):continue
        if len(candidatos)>1 and min(m.start(),len(s)-m.end())>len(s)*.16:continue
        t=s[:m.start()]+' '+s[m.end():]
        if t.strip():s=t
    return limpiar(s)

def procesar(p,lectura,areas=None):
    areas=detectar(p) if areas is None else areas
    excluidos=margenes(p,areas)
    texto=sin_margenes(lectura['texto'],excluidos)
    return dict(lectura,texto=texto,zonas=areas,excluidos=excluidos,caracteres_antes=len(lectura['texto']))

if __name__=='__main__':
    from recursos import recibir
    if not recibir(URL,MODELO,26149866,SHA):raise OSError('Faltan pesos')
