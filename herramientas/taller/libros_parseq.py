"""PARSeq local para texto latino impreso y escenas. Inferencia libre sin listas de palabras."""
from functools import lru_cache
from pathlib import Path
import string
import numpy as np
from PIL import Image
import onnxruntime as ort

MODELO=Path(__file__).resolve().parents[2]/'salida/recursos/palabras/modelos/parseq-small'
ALFABETO='\0'+string.digits+string.ascii_lowercase+string.ascii_uppercase+string.punctuation
BOS=95
EOS=0

@lru_cache(maxsize=2)
def sesiones(hilos=2):
    op=ort.SessionOptions()
    op.intra_op_num_threads=hilos
    op.inter_op_num_threads=1
    op.add_session_config_entry('session.intra_op.allow_spinning','0')
    return tuple(ort.InferenceSession(str(MODELO/f'{f}.onnx'),op,providers=['CPUExecutionProvider'])
                 for f in ('vision','lenguaje'))

def preparar(im):
    a=im.convert('RGB').resize((128,32),Image.Resampling.BICUBIC)
    return (np.asarray(a,dtype=np.float32)/127.5-1.).transpose(2,0,1)

def inferencia(ims,hilos=2,refinar=1):
    encoder,decoder=sesiones(hilos)
    x=np.stack([preparar(im) for im in ims])
    k,v=encoder.run(None,{'imagen':x})
    n=len(ims)
    indices=np.arange(26,dtype=np.int64)
    def leer(t,consulta,mascara):
        return decoder.run(None,dict(ids=t,contexto=indices[:t.shape[1]],consulta=consulta,
                                     mascara=mascara,claves=k,valores=v))[0]
    bos=np.full((n,1),BOS,np.int64)
    ids=bos
    pasos=[]
    for i in range(26):
        paso=leer(ids,indices[i:i+1],np.zeros((n,1,1,i+1),np.float32))
        pasos.append(paso)
        ids=np.concatenate([ids,paso.argmax(axis=-1).astype(np.int64)],axis=1)
        if (ids==EOS).any(axis=1).all():break
    logits=np.concatenate(pasos,axis=1)
    for _ in range(refinar):
        t=np.concatenate([bos,logits[:,:-1].argmax(axis=-1).astype(np.int64)],axis=1)
        oculta=(t==EOS).cumsum(axis=1)>0
        propia=indices[:,None]+1==indices[:t.shape[1]][None,:]
        mascara=(oculta[:,None,None,:]|propia[None,None]).astype(np.float32)*-1e4
        logits=leer(t,indices,mascara)
    return logits

def extraer(salida):
    datos=[]
    for logits in salida:
        ids=logits.argmax(axis=-1).tolist()
        fin=ids.index(EOS) if EOS in ids else len(ids)
        t=''.join(ALFABETO[i] for i in ids[:fin])
        l=logits[:fin+1]
        p=1./np.exp(l-l.max(axis=1,keepdims=True)).sum(axis=1)
        datos.append(dict(texto=t,minimo=float(p.min()),confianza=float(np.exp(np.log(p).mean()))))
    return datos

def lote(ims,hilos=2):
    return extraer(inferencia(ims,hilos))

def reconocer(im):
    return lote([im])[0]
