"""Lector local de documentos históricos. No se consulta ningún servicio remoto."""
from __future__ import annotations
import base64,json,secrets,socket,subprocess,tempfile,time,urllib.request
import threading
from pathlib import Path
from contextlib import contextmanager
from functools import lru_cache
import numpy as np
import cv2
import pymupdf
from lectura_pdf import limpiar
from historico_modelos import D,ARCHIVOS,autenticar
cv2.setNumThreads(1)
_pdf=threading.Lock()

@lru_cache(maxsize=2)
def validar():
    autenticar()
    return True

def pagina_imagen(ruta,indice=0,lado=896):
    # MuPDF no debe utilizarse simultáneamente desde varios hilos.
    with _pdf,pymupdf.open(ruta) as doc:
        if indice<0 or indice>=len(doc):raise IndexError('Página fuera del intervalo.')
        p=doc[indice]
        n=len(doc)
        esc=min(5.,lado/max(p.rect.width,p.rect.height))
        pix=p.get_pixmap(matrix=pymupdf.Matrix(esc,esc),alpha=False,colorspace=pymupdf.csRGB)
        rgb=np.frombuffer(pix.samples,dtype=np.uint8).reshape(pix.height,pix.width,3)
        return cv2.cvtColor(rgb,cv2.COLOR_RGB2BGR),n

def imagen_datos(im):
    ok,png=cv2.imencode('.png',im,[cv2.IMWRITE_PNG_COMPRESSION,2])
    if not ok:raise ValueError('No se pudo codificar esta imagen.')
    return 'data:image/png;base64,'+base64.b64encode(png).decode('ascii')

def _uniforme(im):
    # Una página uniforme no aporta trazos que el modelo pueda interpretar.
    for c in cv2.split(im):
        a,b,_,_=cv2.minMaxLoc(c)
        if a!=b:return False
    return True

def _sin_texto(im):
    return dict(texto='',metodo='Página uniforme',terminacion='stop',uniforme=True,
                duracion=0.,dimensiones=list(im.shape[:2]))

def _respuesta(f):
    """Detiene la petición si la cola del texto degeneró en repeticiones."""
    trozos=[]
    fin=uso=tiempos=None
    for linea in f:
        if not linea.startswith(b'data:'):continue
        datos=linea[5:].strip()
        if datos==b'[DONE]':break
        evento=json.loads(datos)
        if evento.get('error'):raise RuntimeError('Falló el reconocimiento local.')
        uso=evento.get('usage') or uso
        tiempos=evento.get('timings') or tiempos
        for chunk in evento.get('choices',[]):
            fin=chunk.get('finish_reason') or fin
            fragmento=chunk.get('delta',{}).get('content')
            if fragmento:trozos.append(fragmento)
        if len(trozos)>=64 and len(trozos)%32==0:
            fragmento=''.join(trozos)
            if repeticion(fragmento[-350:])>.48 and repeticion(fragmento)>.20:
                fin='bucle'
                break
    if not fin:raise RuntimeError('Se interrumpió la respuesta del lector local.')
    return dict(choices=[dict(message={'content':''.join(trozos)},finish_reason=fin)],
                usage=uso,timings=tiempos)

class Lector:
    def __init__(self,base,clave):
        self.base=base
        self.clave=clave
        self.nombre,self.indicacion='GLM-OCR local','Text Recognition:'
    def solicitud(self,recurso,data=None,limite=180,flujo=False):
        consulta=urllib.request.Request(self.base+recurso,data=data,headers={
            'Authorization':'Bearer '+self.clave,'Content-Type':'application/json'})
        # Tráfico únicamente local, independiente de los proxies del equipo.
        opener=urllib.request.build_opener(urllib.request.ProxyHandler({}))
        with opener.open(consulta,timeout=limite) as f:
            return _respuesta(f) if flujo else json.load(f)
    def procesar(self,im,prompt=None,n=1250,segunda=False,flujo=False):
        if _uniforme(im):return _sin_texto(im)
        antes=time.monotonic()
        cuerpo={'model':'lector','messages':[{'role':'user','content':[
            {'type':'image_url','image_url':{'url':imagen_datos(im)}},
            {'type':'text','text':prompt or self.indicacion}]}],
            'temperature':0.0,'max_tokens':n,'seed':7897,'stream':flujo,'cache_prompt':False}
        if flujo:cuerpo['stream_options']={'include_usage':True}
        if segunda:
            cuerpo.update(dry_multiplier=1.2,dry_allowed_length=14,dry_penalty_last_n=256)
        r=self.solicitud('/v1/chat/completions',json.dumps(cuerpo).encode('utf8'),flujo=flujo)
        salida=r['choices'][0]
        texto=limpiar(salida['message']['content'] or '')
        return dict(texto=texto,metodo=self.nombre,terminacion=salida['finish_reason'],
                    tokens=r.get('usage'),tiempos=r.get('timings'),duracion=time.monotonic()-antes,
                    dimensiones=list(im.shape[:2]))
    def pagina(self,ruta,indice=0,lado=896,**kw):
        im,paginas=pagina_imagen(ruta,indice,lado)
        r=self.procesar(im,**kw)
        r.update(pagina=indice+1,paginas=paginas)
        return r

@contextmanager
def sesion(paralelo=1,gpu=True,log=None):
    validar()
    archivos=ARCHIVOS
    with socket.socket(socket.AF_INET,socket.SOCK_STREAM) as s:
        s.bind(('127.0.0.1',0))
        puerto=s.getsockname()[1]
    with tempfile.TemporaryDirectory() as td:
        clave=secrets.token_urlsafe(32)
        fichero=Path(td)/'sesion.txt'
        fichero.write_text(clave,'utf8')
        args=[str(D/'llama-server.exe'),'-m',str(D/archivos[1][1]),'--mmproj',str(D/archivos[2][1]),
              '--alias','lector','-t','3','-tb','3','-ngl','99' if gpu else '0',
              '--host','127.0.0.1','--port',str(puerto),'--api-key-file',str(fichero),
              '-np',str(paralelo),'-c',str(4096*paralelo),'-b','1024','-ub','1024',
              '--offline','--no-ui','--no-warmup']
        if not gpu:args+=['--no-mmproj-offload']
        if log is not None:log=Path(log).open('wb')
        try:
            proc=subprocess.Popen(args,cwd=D,stdin=subprocess.DEVNULL,stdout=log or subprocess.DEVNULL,
                                  stderr=subprocess.STDOUT,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
            try:
                lector=Lector('http://127.0.0.1:'+str(puerto),clave)
                inicio=time.monotonic()
                while time.monotonic()-inicio<75:
                    if proc.poll() is not None:raise RuntimeError('No se inició el lector local.')
                    try:
                        if lector.solicitud('/health',limite=2).get('status')=='ok':break
                    except OSError:time.sleep(.2)
                else:raise TimeoutError('El modelo no inició a tiempo.')
                yield lector
            finally:
                if proc.poll() is None:
                    proc.terminate()
                    try:proc.wait(5)
                    except subprocess.TimeoutExpired:
                        proc.kill()
                        proc.wait(5)
        finally:
            if log is not None:log.close()

def leer(ruta,indice=0,idioma='eng'):
    im,paginas=pagina_imagen(ruta,indice)
    if _uniforme(im):return dict(_sin_texto(im),pagina=indice+1,paginas=paginas)
    with sesion() as lector:
        r=dict(lector.procesar(im,flujo=True),pagina=indice+1,paginas=paginas)
        return revisar(ruta,lector,r,indice)

def repeticion(texto,n=7):
    texto=texto.casefold()
    palabras=texto.split()
    tasa=0.
    if len(palabras)>=48:
        total=len(palabras)-n+1
        grupos={tuple(palabras[i:i+n]) for i in range(total)}
        tasa=1.-len(grupos)/total
    # Detectar también bucles de signos o escrituras que carecen de espacios.
    if len(texto)>=220:
        total=len(texto)-63
        tasa=max(tasa,1.-len({texto[i:i+64] for i in range(total)})/total)
    return tasa

def incompleta(r):
    return (r.get('terminacion')!='stop' or not r.get('texto','').strip()
            or repeticion(r['texto'])>.20)

def bandas(im):
    # Separar por un valle de tinta en la zona central. Mantener todo el ancho
    # en páginas verticales y las dos caras de pliegos anchos por separado.
    h,w=im.shape[:2]
    doble=w>=1.24*h
    g=cv2.cvtColor(im,cv2.COLOR_BGR2GRAY)
    fondo=cv2.GaussianBlur(g,(29,29),7)
    tinta=cv2.subtract(fondo,g)
    proy=np.maximum(tinta.astype('f')-12.,0.).mean(axis=0 if doble else 1)
    d=len(proy)
    proy=np.convolve(proy,np.array([.1,.2,.4,.2,.1]),'same')
    candidatos=np.arange(int(.425*d),int(.575*d))
    if not len(candidatos):return [im]
    coste=proy[candidatos]+np.abs(candidatos-d/2)*.035*np.mean(proy)/max(1,.075*d)
    k=int(candidatos[np.argmin(coste)])
    piezas=[im[:,:k],im[:,k:]] if doble else [im[:k],im[k:]]
    return [cv2.copyMakeBorder(q,10,10,10,10,cv2.BORDER_CONSTANT,value=(255,255,255))
            for q in piezas if min(q.shape[:2])>1]

def revisar(ruta,lector,r,indice=0,imagen=None):
    if r.get('uniforme') or not incompleta(r):return r
    if imagen is None:im,_=pagina_imagen(ruta,indice,1344)
    else:im=_ajustar(imagen,1344)
    resultados=[lector.procesar(q,n=1100,segunda=True) for q in bandas(im)]
    # Una segunda salida en bucle jamás se incorpora a la transcripción.
    elegidas=[p for p in resultados if p.get('texto') and repeticion(p['texto'])<=.20]
    texto='\n\n'.join(p['texto'] for p in elegidas)
    parcial=len(elegidas)!=len(resultados) or any(incompleta(p) for p in elegidas)
    metodo=r.get('metodo','Lectura local')+' por secciones'
    if parcial:metodo+=' · lectura parcial, revisa el original'
    segundos=sum(x['duracion'] for x in resultados)
    return dict(r,texto=texto,metodo=metodo,terminacion='parcial' if parcial else 'stop',
              duracion=r.get('duracion',0)+segundos,revision=dict(
              partes=len(resultados),aceptadas=len(elegidas),parcial=parcial,
              terminacion_previa=r.get('terminacion'),repeticion_previa=repeticion(r.get("texto","")),
              segundos=segundos))

def _ajustar(im,lado):
    h,w=im.shape[:2]
    esc=min(5.,lado/max(h,w))
    return cv2.resize(im,(max(1,round(w*esc)),max(1,round(h*esc))),
                      interpolation=cv2.INTER_AREA if esc<1 else cv2.INTER_CUBIC)

def _bgr(im):
    from PIL import Image
    if isinstance(im,Image.Image):
        if im.mode.startswith('I;16'):return _bgr(np.asarray(im,dtype=np.uint16))
        if im.mode in ('RGBA','LA') or 'transparency' in im.info:
            con_alpha=im.convert('RGBA')
            im=Image.alpha_composite(Image.new('RGBA',im.size,'white'),con_alpha)
        return cv2.cvtColor(np.asarray(im.convert('RGB')),cv2.COLOR_RGB2BGR)
    im=np.asarray(im)
    if im.dtype==np.uint16:im=(im>>8).astype(np.uint8)
    if im.dtype!=np.uint8 or not im.size:raise ValueError('Se requiere una imagen de 8 o 16 bits.')
    if im.ndim==2:return cv2.cvtColor(im,cv2.COLOR_GRAY2BGR)
    if im.ndim==3 and im.shape[2]==3:return im
    if im.ndim==3 and im.shape[2]==4:
        alpha=im[:,:,3:4].astype(np.uint16)
        return ((im[:,:,:3]*alpha+(255-alpha)*255+127)//255).astype(np.uint8)
    raise ValueError('Se requiere una imagen PIL, BGR, BGRA o en escala de grises.')

def leer_imagen(im,lector=None):
    """Lee una página PIL o de OpenCV. Reutiliza la sesión opcional durante un lote."""
    bgr=_bgr(im)
    reducido=_ajustar(bgr,896)
    if _uniforme(reducido):return _sin_texto(reducido)
    def procesar(local):
        return revisar(None,local,local.procesar(reducido,flujo=True),imagen=bgr)
    if lector is not None:return procesar(lector)
    with sesion() as local:return procesar(local)
