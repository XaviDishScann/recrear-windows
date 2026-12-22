"""Alternativa híbrida. Lectura nativa si ya hay texto o Tesseract en el motor compilado."""
import subprocess, json, os
from lectura_pdf import limpiar
from rutas import PROGRAMA, SALIDA
import pymupdf
D=SALIDA/'recursos/olm'

def leer(ruta,indice=0,idioma='eng'):
    with pymupdf.open(ruta) as doc:
        p=doc[indice]
        texto=p.get_text()
        if sum(c.isalnum() for c in texto)>100 and texto.count('\ufffd')<len(texto)*.01:
            return dict(texto=limpiar(texto),metodo='texto nativo',pagina=indice+1,paginas=len(doc))
        n=len(doc)
    tessdata=D/'modelos/tessdata' if idioma=='eng' else PROGRAMA/'tessdata'
    r=subprocess.run([str(PROGRAMA/'LeerPagina.exe'),str(ruta),str(indice),str(tessdata),idioma],
        creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0),capture_output=True,timeout=150,
        env=dict(os.environ,RAYON_NUM_THREADS='1',RECREAR_SIN_RED='1'))
    if r.returncode:raise ValueError(r.stderr.decode('utf8','replace')[-200:])
    z=json.loads(r.stdout)
    assert z['pagina']==indice+1 and z['paginas']==n
    z['texto']=limpiar(z['texto'])
    return z
