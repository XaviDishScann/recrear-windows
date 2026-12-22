"""Convierte pesos CLIP4STR-B en safetensors a grafos ONNX independientes."""
import json,gc,hashlib,struct
import numpy as np
import convertir_parseq as conv
from convertir_parseq import Grafo,T

from pathlib import Path
import sys
D=Path(sys.argv[1]) if __name__=='__main__' else conv.MODELOS/'CLIP4STR-B-STR'
def cargar():
    ruta=D/'model.safetensors'
    with ruta.open('rb') as f:
        assert hashlib.file_digest(f,'sha256').hexdigest()=='3e775edc4e3c71ff78cc4a97f6c206bd1f410a20d7741cab26eb8bf55f64651b'
        f.seek(0)
        n=struct.unpack('<Q',f.read(8))[0]
        cabecera=json.loads(f.read(n))
    salida={}
    for k,q in cabecera.items():
        if k=='__metadata__':continue
        assert q['dtype']=='F32' and k.startswith('nodes.model.')
        a,b=q['data_offsets']
        assert int(np.prod(q['shape']))*4==b-a
        salida[k[12:]]=np.memmap(ruta,dtype='<f4',mode='r',offset=n+8+a,shape=tuple(q['shape']))
    return salida

class Bloque(Grafo):
    def cabezas(self,x,h):
        v=self.nodo('Reshape',x,[0,0,h,64])
        return self.nodo('Transpose',v,perm=[0,2,1,3])

    def atencion(self,q,k,v,h,mascara=None):
        k_t=self.nodo('Transpose',k,perm=[0,1,3,2])
        a=self.nodo('Mul',self.nodo('MatMul',q,k_t),np.float32(.125))
        if mascara:a=self.nodo('Add',a,mascara)
        ctx=self.nodo('MatMul',self.nodo('Softmax',a,axis=-1),v)
        return self.nodo('Reshape',self.nodo('Transpose',ctx,perm=[0,2,1,3]),[0,0,h*64])

    def capas(self,x,prefijo,h,mask=None):
        for i in range(12):
            p=f'{prefijo}.encoder.layers.{i}.'
            u=self.norma(x,p+'layer_norm1')
            q,k,v=[self.cabezas(self.lineal(u,p+'self_attn.'+l+'_proj'),h) for l in 'qkv']
            a=self.atencion(q,k,v,h,mask)
            x=self.nodo('Add',x,self.lineal(a,p+'self_attn.out_proj'))
            u=self.lineal(self.norma(x,p+'layer_norm2'),p+'mlp.fc1')
            u=self.nodo('Mul',u,self.nodo('Sigmoid',self.nodo('Mul',u,np.float32(1.702))))
            x=self.nodo('Add',x,self.lineal(u,p+'mlp.fc2'))
        return x

    def visual(self):
        p='clip.vision_model.'
        x=self.nodo('Conv','imagen',self.w[p+'embeddings.patch_embedding.weight'],strides=[16,16])
        x=self.nodo('Transpose',self.nodo('Reshape',x,[0,768,196]),perm=[0,2,1])
        x=self.nodo('Pad',x,[0,1,0,0,0,0])
        pos=self.w[p+'embeddings.position_embedding.weight'].copy()
        pos[0]+=self.w[p+'embeddings.class_embedding']
        x=self.norma(self.nodo('Add',x,pos),p+'pre_layrnorm')
        x=self.capas(x,p[:-1],12)
        x=self.norma(x,p+'post_layernorm')
        x=self.nodo('MatMul',x,self.w['clip.visual_projection.weight'].T.copy())
        self.guardar('vision',[('imagen',T.FLOAT,['N',3,224,224])],[(x,['N',197,512])])

    def texto(self):
        p='clip.text_model.'
        x=self.nodo('Gather',self.w[p+'embeddings.token_embedding.weight'],'tokens',axis=0)
        x=self.nodo('Add',x,self.w[p+'embeddings.position_embedding.weight'][:16])
        x=self.capas(x,p[:-1],8,self.constante(np.triu(np.full((16,16),-1e4,'f'),1)))
        x=self.norma(x,p+'final_layer_norm')
        x=self.nodo('MatMul',x,self.w['clip.text_projection.weight'].T.copy())
        self.guardar('texto',[('tokens',T.INT64,['N',16])],[(x,['N',16,512])])

    def contexto(self,nombre):
        _,k,v=self.proyecciones('decoder.layers.0.cross_attn')
        a,b=[self.cabezas(self.afin('memoria',*param),8) for param in (k,v)]
        self.guardar(nombre,[('memoria',T.FLOAT,['N','S',512])],[(a,['N',8,'S',64]),(b,['N',8,'S',64])])

    def lenguaje(self,nombre):
        p='decoder.layers.0.'
        pos=self.w['pos_queries'][0]
        dic=self.w['text_embed.embedding.weight']*np.float32(512**.5)
        nulos=np.concatenate([np.zeros_like(pos[:1]),pos[:-1]])
        x=self.nodo('Gather',dic,'ids',axis=0)
        x=self.nodo('Add',x,self.nodo('Gather',nulos,'contexto',axis=0))
        y=self.nodo('Gather',pos,'consulta',axis=0)
        y=self.nodo('Unsqueeze',y,[0])
        u=self.norma(y,p+'norm_q')
        c=self.norma(x,p+'norm_c')
        wq,wk,wv=self.proyecciones(p+'self_attn')
        q,k,v=[self.cabezas(self.afin(z,*param),8) for z,param in ((u,wq),(c,wk),(c,wv))]
        u=self.atencion(q,k,v,8,'mascara')
        y=self.nodo('Add',y,self.lineal(u,p+'self_attn.out_proj'))
        qc=self.proyecciones(p+'cross_attn')[0]
        q=self.cabezas(self.afin(self.norma(y,p+'norm1'),*qc),8)
        u=self.atencion(q,'claves','valores',8)
        y=self.nodo('Add',y,self.lineal(u,p+'cross_attn.out_proj'))
        u=self.lineal(self.norma(y,p+'norm2'),p+'linear1')
        u=self.lineal(self.nodo('Gelu',u),p+'linear2')
        y=self.norma(self.nodo('Add',y,u),'decoder.norm')
        out=self.lineal(y,'head')
        entradas=[('ids',T.INT64,['N','L']),('contexto',T.INT64,['L']),('consulta',T.INT64,['Q']),
                  ('mascara',T.FLOAT,['N',1,'Q','L']),('claves',T.FLOAT,['N',8,'S',64]),('valores',T.FLOAT,['N',8,'S',64])]
        self.guardar(nombre,entradas,[(out,['N','Q',95])])

if __name__=='__main__':
    conv.D=D
    w=cargar()
    Bloque(w).visual()
    gc.collect()
    Bloque(w).texto()
    gc.collect()
    for nombre in ['visual','cross']:
        prefijo=nombre+'_decoder.'
        pesos={k[len(prefijo):]:v for k,v in w.items() if k.startswith(prefijo)}
        Bloque(pesos).contexto(nombre+'_kv')
        Bloque(pesos).lenguaje(nombre+'_decoder')
