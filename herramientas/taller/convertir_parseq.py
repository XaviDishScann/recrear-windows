"""Conversión local de los pesos de baudm/parseq-small a dos grafos CPU de ONNX.
No se deserializan objetos Python de terceros. El lector solo analiza la forma
y el nombre de tensores contiguos del artefacto verificado. La decodificación
puede reutilizar claves y valores visuales sin reproyectarlos para cada letra.
"""
import hashlib, pickletools, sys, zipfile
from pathlib import Path
import numpy as np

MODELOS=Path(__file__).resolve().parents[2]/'salida/recursos/palabras/modelos'
D=Path(sys.argv[1]) if __name__=='__main__' else MODELOS/'parseq-small'
import onnx
from onnx import helper as H, numpy_helper as NH, TensorProto as T

def tensores():
    ruta=D/'pytorch_model.bin'
    assert hashlib.sha256(ruta.read_bytes()).hexdigest()=='bb5792a68e367476abca029cbf8699abc805f3d3dc7e57aae45c8ec4f7b7cd00'
    data={}
    with zipfile.ZipFile(ruta) as ar:
        ops=[]
        for op,a,_ in pickletools.genops(ar.read('archive/data.pkl')):
            if op.name=='SETITEMS':break
            ops.append((op.name,a))
        nombres=[a for op,a in ops if op=='BINUNICODE' and a not in ('cpu','storage') and not a.isdigit()]
        indices=[a for op,a in ops if op=='BINUNICODE' and a.isdigit()]
        inicios=[j+1 for j,(op,a) in enumerate(ops) if op=='BINPERSID']
        assert len(nombres)==len(inicios)==175 and indices==list(map(str,range(175)))
        for nombre,j,pos in zip(nombres,indices,inicios,strict=True):
            assert ops[pos][1]==0
            dims=[]
            for op,n in ops[pos+1:pos+8]:
                if op.startswith('TUPLE'):break
                if op=='MARK':continue
                assert op.startswith('BININT')
                dims.append(n)
            a=np.frombuffer(ar.read('archive/data/'+j),dtype='<f4').reshape(dims)
            assert np.isfinite(a).all()
            data[nombre]=a
    return data

class Grafo:
    def __init__(self,w):
        self.w=w
        self.valores=[]
        self.operaciones=[]

    def constante(self,dato):
        n=f'w{len(self.valores)}'
        self.valores.append(NH.from_array(np.asarray(dato),n))
        return n

    def nodo(self,tipo,*ins,**prop):
        clave=f'y{len(self.operaciones)}'
        entradas=[a if isinstance(a,str) else self.constante(a) for a in ins]
        self.operaciones.append(H.make_node(tipo,entradas,[clave],**prop))
        return clave

    def afin(self,x,peso,sesgo):
        return self.nodo('Add',self.nodo('MatMul',x,peso.T.copy()),sesgo)

    def lineal(self,x,capa):
        return self.afin(x,self.w[capa+'.weight'],self.w[capa+'.bias'])

    def norma(self,x,capa):
        return self.nodo('LayerNormalization',x,self.w[capa+'.weight'],self.w[capa+'.bias'],
                         axis=-1,epsilon=1e-6 if capa.startswith('encoder.') else 1e-5)

    def cabezas(self,x,h):
        v=self.nodo('Reshape',x,[0,0,h,384//h])
        return self.nodo('Transpose',v,perm=[0,2,1,3])

    def proyecciones(self,capa):
        return list(zip(np.split(self.w[capa+'.in_proj_weight'],3),np.split(self.w[capa+'.in_proj_bias'],3)))

    def atencion(self,q,k,v,h,mascara=None):
        k_t=self.nodo('Transpose',k,perm=[0,1,3,2])
        a=self.nodo('MatMul',q,k_t)
        a=self.nodo('Mul',a,np.float32((384//h)**-.5))
        if mascara:a=self.nodo('Add',a,mascara)
        a=self.nodo('Softmax',a,axis=-1)
        ctx=self.nodo('MatMul',a,v)
        return self.nodo('Reshape',self.nodo('Transpose',ctx,perm=[0,2,1,3]),[0,0,384])

    def guardar(self,nombre,entradas,salidas):
        entrada=[H.make_tensor_value_info(n,t,dims) for n,t,dims in entradas]
        salida=[H.make_tensor_value_info(n,T.FLOAT,dims) for n,dims in salidas]
        grafo=H.make_graph(self.operaciones,nombre,entrada,salida,self.valores)
        modelo=H.make_model(grafo,producer_name='Recrear',opset_imports=[H.make_opsetid('',20)])
        onnx.checker.check_model(modelo)
        p=D/(nombre+'.onnx')
        onnx.save(modelo,p)
        print(p,p.stat().st_size,flush=True)

    def vision(self):
        p='encoder.patch_embed.proj.'
        x=self.nodo('Conv','imagen',self.w[p+'weight'],self.w[p+'bias'],strides=[4,8])
        x=self.nodo('Transpose',self.nodo('Reshape',x,[0,384,128]),perm=[0,2,1])
        x=self.nodo('Add',x,self.w['encoder.pos_embed'])
        for j in range(12):
            p=f'encoder.blocks.{j}.'
            u=self.norma(x,p+'norm1')
            u=self.lineal(u,p+'attn.qkv')
            u=self.nodo('Reshape',u,[0,128,3,6,64])
            q,k,v=[self.nodo('Transpose',self.nodo('Gather',u,np.int64(i),axis=2),perm=[0,2,1,3]) for i in range(3)]
            ctx=self.atencion(q,k,v,6)
            x=self.nodo('Add',x,self.lineal(ctx,p+'attn.proj'))
            y=self.lineal(self.norma(x,p+'norm2'),p+'mlp.fc1')
            y=self.lineal(self.nodo('Gelu',y),p+'mlp.fc2')
            x=self.nodo('Add',x,y)
        x=self.norma(x,'encoder.norm')
        _,k,v=self.proyecciones('decoder.layers.0.cross_attn')
        a,b=[self.cabezas(self.afin(x,*param),12) for param in (k,v)]
        self.guardar('vision',[('imagen',T.FLOAT,['N',3,32,128])],[(a,['N',12,128,32]),(b,['N',12,128,32])])

    def lenguaje(self):
        p='decoder.layers.0.'
        pos=self.w['pos_queries'][0]
        dic=self.w['text_embed.embedding.weight']*np.float32(384**.5)
        nulos=np.concatenate([np.zeros_like(pos[:1]),pos[:-1]])
        x=self.nodo('Gather',dic,'ids',axis=0)
        x=self.nodo('Add',x,self.nodo('Gather',nulos,'contexto',axis=0))
        y=self.nodo('Gather',pos,'consulta',axis=0)
        y=self.nodo('Unsqueeze',y,[0])
        u=self.norma(y,p+'norm_q')
        c=self.norma(x,p+'norm_c')
        wq,wk,wv=self.proyecciones(p+'self_attn')
        q,k,v=[self.cabezas(self.afin(z,*param),12) for z,param in ((u,wq),(c,wk),(c,wv))]
        u=self.atencion(q,k,v,12,'mascara')
        y=self.nodo('Add',y,self.lineal(u,p+'self_attn.out_proj'))
        qc=self.proyecciones(p+'cross_attn')[0]
        q=self.cabezas(self.afin(self.norma(y,p+'norm1'),*qc),12)
        u=self.atencion(q,'claves','valores',12)
        y=self.nodo('Add',y,self.lineal(u,p+'cross_attn.out_proj'))
        u=self.lineal(self.norma(y,p+'norm2'),p+'linear1')
        u=self.lineal(self.nodo('Gelu',u),p+'linear2')
        y=self.norma(self.nodo('Add',y,u),'decoder.norm')
        out=self.lineal(y,'head')
        entradas=[('ids',T.INT64,['N','L']),('contexto',T.INT64,['L']),('consulta',T.INT64,['Q']),
                  ('mascara',T.FLOAT,['N',1,'Q','L']),('claves',T.FLOAT,['N',12,128,32]),('valores',T.FLOAT,['N',12,128,32])]
        self.guardar('lenguaje',entradas,[(out,['N','Q',95])])

if __name__=='__main__':
    pesos=tensores()
    Grafo(pesos).vision()
    Grafo(pesos).lenguaje()
