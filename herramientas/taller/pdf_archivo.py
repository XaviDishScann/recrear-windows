"""Escaneo de papel, eliminación de sombras lentas y enderezado antes del OCR."""
from pathlib import Path
from tempfile import TemporaryDirectory
from pdf_renglones import D
from rutas import PROGRAMA
from lectura_pdf import limpiar
import pymupdf, numpy as np, cv2, json, subprocess, os
cv2.setNumThreads(1)

def enderezar(foto):
    a=cv2.resize(foto,None,fx=0.4,fy=0.4,interpolation=cv2.INTER_AREA)
    _,m=cv2.threshold(a,0,255,cv2.THRESH_BINARY_INV|cv2.THRESH_OTSU)
    n,z,medidas,_=cv2.connectedComponentsWithStats(m,8)
    tinta=medidas[:,cv2.CC_STAT_AREA]
    componentes=(tinta>=3)&(tinta<=390)&(medidas[:,cv2.CC_STAT_HEIGHT]>=3)
    componentes[0]=False
    if componentes.sum()<40:return foto
    y,x=np.nonzero(componentes[z])
    def contraste(ang):
        beta=np.tan(ang*np.pi/180)
        indices=(y+beta*(x-a.shape[1]*.5)+a.shape[1]).astype('i')
        proy=np.bincount(indices)
        return float(np.sum(np.diff(proy)**2))
    elegido=max(np.arange(-4,4.01,.25),key=contraste)
    if abs(elegido)<.12 or contraste(elegido)<1.1*contraste(0):return foto
    alto,ancho=foto.shape
    t=cv2.getRotationMatrix2D((ancho*.5,alto*.5),-elegido,1.)
    return cv2.warpAffine(foto,t,(ancho,alto),flags=cv2.INTER_CUBIC,borderValue=255)

def leer(ruta,indice=0,idioma='eng'):
    with pymupdf.open(ruta) as doc:
        p=doc[indice]
        n=len(doc)
        w,h=p.rect.width,p.rect.height
        k=min(4,2500/max(w,h))
        pix=p.get_pixmap(matrix=pymupdf.Matrix(k,k),alpha=False,colorspace=pymupdf.csGRAY)
        m=np.frombuffer(pix.samples,dtype='B').reshape(pix.height,pix.width)
    if min(m.shape)<40:raise ValueError('Imagen demasiado estrecha.')
    if np.median(m)<110:m=255-m
    mini=cv2.resize(m,None,fx=.25,fy=.25,interpolation=cv2.INTER_AREA)
    fondo=cv2.morphologyEx(mini,cv2.MORPH_CLOSE,cv2.getStructuringElement(cv2.MORPH_ELLIPSE,(11,11)))
    fondo=cv2.GaussianBlur(fondo,(9,9),2)
    normal=cv2.divide(m,np.maximum(40,cv2.resize(fondo,(m.shape[1],m.shape[0]))),scale=255)
    oscuro=np.percentile(normal,.7)
    normal=np.clip((normal.astype('f')-oscuro)*(255/max(55,243-oscuro)),0,255).astype('B')
    normal=enderezar(normal)
    tessdata=D/'modelos/tessdata' if idioma=='eng' else PROGRAMA/'tessdata'
    with TemporaryDirectory() as carpeta:
        entrada=Path(carpeta)/'pagina.png'
        entrada.write_bytes(cv2.imencode('.png',normal)[1].tobytes())
        resp=subprocess.run([str(PROGRAMA/'LeerPagina.exe'),str(entrada),'0',str(tessdata),idioma],
            creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0),capture_output=True,timeout=120,
            env=dict(os.environ,RAYON_NUM_THREADS='1',RECREAR_SIN_RED='1'))
        if resp.returncode:raise ValueError(resp.stderr.decode('utf8','replace')[-200:])
    z=json.loads(resp.stdout)
    z.update(texto=limpiar(z['texto']),metodo='papel escaneado',pagina=indice+1,paginas=n)
    return z
