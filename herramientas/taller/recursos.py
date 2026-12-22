"""Descargas de los modelos opcionales con verificación de su integridad."""
from pathlib import Path
import urllib.request as u, hashlib, time
BASE=Path(__file__).resolve().parents[2]/'salida/recursos'
def recibir(link,path,n,dig=None,git=None):
    if path.is_file() and path.stat().st_size==n and dig:
        with path.open('rb') as f:
            if hashlib.file_digest(f,'sha256').hexdigest()==dig:return True
    path.parent.mkdir(parents=True,exist_ok=True)
    for i in range(4):
        try:
            tmp=path.with_suffix('.parcial')
            h=hashlib.sha256()
            h1=hashlib.sha1(('blob '+str(n)+'\0').encode())
            with u.urlopen(link,timeout=70) as src,tmp.open('wb') as f:
                while b:=src.read(1024*512):
                    if f.tell()+len(b)>n:raise ValueError('Tamaño inesperado')
                    h.update(b)
                    h1.update(b)
                    f.write(b)
            if tmp.stat().st_size!=n or (dig and h.hexdigest()!=dig) or (git and h1.hexdigest()!=git):
                raise ValueError('Verificación de archivo')
            tmp.replace(path)
            return True
        except Exception as ex:
            if i==3:print('Error',path.name,str(ex)[:100],flush=True)
            else:time.sleep((3 if getattr(ex,'code',0)!=429 else 35)*(i+1))
    return False
