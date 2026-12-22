"""Segunda lectura de escenas con CLIP4STR-B y su codificador de subpalabras.
No se entrega texto adicional, ni listas de candidatos, al modelo.
"""
import json, re
from functools import lru_cache
import numpy as np
import onnxruntime as ort
from PIL import Image
import libros_parseq as base

RUTA=base.MODELO.parent/'CLIP4STR-B-STR'
LIMITE=.98
INDICES=np.arange(26,dtype=np.int64)


@lru_cache(maxsize=6)
def sesion(nombre):
    op=ort.SessionOptions()
    op.intra_op_num_threads=2
    op.inter_op_num_threads=1
    op.add_session_config_entry('session.intra_op.allow_spinning','0')
    return ort.InferenceSession(str(RUTA/(nombre+'.onnx')),sess_options=op,providers=['CPUExecutionProvider'])

@lru_cache(maxsize=1)
def vocabulario():
    codigos=json.loads((RUTA/'vocab.json').read_bytes())
    uniones={tuple(s.split()):i for i,s in enumerate((RUTA/'merges.txt').read_text('utf8').splitlines()[1:])}
    return codigos,uniones

def tokens(cadena):
    codigo,union=vocabulario()
    salida=[49406]
    for parte in re.findall('[a-z]+|[0-9]',re.sub('[^a-z0-9]','',cadena.lower())):
        unidades=list(parte[:-1])+[parte[-1]+'</w>']
        while len(unidades)>1:
            pares=list(zip(unidades,unidades[1:]))
            par=min(pares,key=lambda p:union.get(p,10**9))
            if par not in union:break
            i=0
            grupo=[]
            while i<len(unidades):
                if i<len(pares) and pares[i]==par:
                    grupo.append(''.join(par))
                    i+=2
                else:
                    grupo.append(unidades[i])
                    i+=1
            unidades=grupo
        salida.extend(codigo[x] for x in unidades)
    salida=salida[:15]+[49407]
    return salida+[0]*(16-len(salida))

def preparar(im):
    x=im.convert('RGB').resize((224,224),Image.Resampling.BICUBIC)
    centro=np.array([.48145466,.4578275,.40821073],'f')
    escala=np.array([.26862954,.26130258,.27577711],'f')
    return ((np.asarray(x,dtype='f')/255.-centro)/escala).transpose(2,0,1)

def memoria_visual(ims):
    x=np.stack([preparar(im) for im in ims])
    return sesion('vision').run(None,{'imagen':x})[0]

def memoria_mixta(visual,salida):
    ids=np.array([tokens(z['texto']) for z in base.extraer(salida)],np.int64)
    rasgos=sesion('texto').run(None,{'tokens':ids})[0]
    return np.concatenate([visual,rasgos],axis=1)

def decodificar(memoria,rama,pasos=26,previa=None):
    k,v=sesion(rama+'_kv').run(None,{'memoria':memoria})
    motor=sesion(rama+'_decoder')
    n=len(memoria)
    bos=np.full((n,1),base.BOS,np.int64)
    def leer(t,q,m):
        return motor.run(None,dict(ids=t,contexto=INDICES[:t.shape[1]],consulta=q,
                                   mascara=m,claves=k,valores=v))[0]
    if previa is not None:
        t=np.concatenate([bos,previa[:,:-1].argmax(axis=-1).astype(np.int64)],axis=1)
        oculta=(t==base.EOS).cumsum(axis=1)>0
        propia=INDICES[:,None]+1==INDICES[:t.shape[1]][None,:]
        mascara=(oculta[:,None,None,:]|propia[None,None]).astype(np.float32)*-1e4
        return leer(t,INDICES,mascara)
    ids=bos
    resultados=[]
    for i in range(pasos):
        l=leer(ids,INDICES[i:i+1],np.zeros((n,1,1,i+1),np.float32))
        resultados.append(l)
        ids=np.concatenate([ids,l.argmax(axis=-1).astype(np.int64)],axis=1)
        if rama=='visual' and (ids==base.EOS).any(axis=1).all():break
    return np.concatenate(resultados,axis=1)

def leer(ims):
    m=memoria_visual(ims)
    visual=decodificar(m,'visual')
    cruce=decodificar(memoria_mixta(m,visual),'cross',pasos=visual.shape[1])
    visual=decodificar(m,'visual',previa=visual)
    cruce=decodificar(memoria_mixta(m,visual),'cross',previa=cruce)
    return [dict(y,visual=x) for x,y in zip(base.extraer(visual),base.extraer(cruce),strict=True)]

def revisar(im,anterior):
    if anterior.get('minimo',0)>=LIMITE and anterior.get('texto'):return anterior
    return dict(leer([im])[0],previa=anterior)
