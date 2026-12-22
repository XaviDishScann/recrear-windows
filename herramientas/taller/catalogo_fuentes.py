"""Importación explícita de archivos estáticos Fontsource, sin instalar fuentes en Windows.

No accede a ningún documento ni a resultados de pruebas. La galería lee el índice
local publicado al final. Se conservan licencia y huellas por familia. Para ejecutar
de nuevo se reutilizan solo las descargas verificadas. No se ejecutan paquetes.
"""
import concurrent.futures as cf
from pathlib import Path
import json,os,re,time,urllib.request,urllib.error,hashlib
from io import BytesIO
from fontTools.ttLib import TTFont

BASE=Path(__file__).resolve().parents[2]/'salida'/'catalogo-fuentes'/'abiertas'
URL='https://api.fontsource.org/v1/fonts'
def sha(b):return hashlib.sha256(b).hexdigest()

def leer(url,tope):
    for k in range(3):
        try:
            req=urllib.request.Request(url,headers={'User-Agent':'Recrear-local/1.0'})
            with urllib.request.urlopen(req,timeout=12) as r:
                datos=r.read(tope+1)
                if len(datos)>tope:raise ValueError('Archivo excesivo')
                return datos,r.headers.get('x-jsd-version')
        except (OSError,TimeoutError) as exc:
            if k==2 or getattr(exc,'code',0) in (400,401,403,404):raise
            time.sleep((2**k)*(.6 if getattr(exc,'code',0)!=429 else 10))

def guardar(p,datos):
    tmp=p.with_suffix(p.suffix+'.tmp')
    tmp.write_bytes(datos)
    os.replace(tmp,p)

def grabar(p,x):guardar(p,json.dumps(x,ensure_ascii=False,indent=1).encode('utf8'))

def importar(item):
    ident=item['id']
    try:
        if not re.fullmatch(r'[a-z0-9][a-z0-9-]{0,90}',ident):raise ValueError('Identificador inválido')
        carpeta=BASE/ident
        archivo=carpeta/'normal.woff2'
        licencia=carpeta/'LICENSE'
        ficha=carpeta/'fuente.json'
        if ficha.exists() and archivo.exists() and licencia.exists():
            obj=json.loads(ficha.read_text(encoding='utf8'))
            if sha(archivo.read_bytes())==obj['sha256'] and sha(licencia.read_bytes())==obj['sha256_licencia']:return obj
        prefijo=f'https://cdn.jsdelivr.net/npm/@fontsource/{ident}@'
        url=prefijo+f'latest/files/{ident}-latin-400-normal.woff2'
        datos,version=leer(url,1_500_000)
        if not version or not re.fullmatch(r'[0-9]+\.[0-9]+\.[0-9]+',version):raise ValueError('Versión ausente')
        if not datos.startswith(b'wOF2') or int.from_bytes(datos[16:20],'big')>8_000_000:raise ValueError('No es una WOFF2 pequeña')
        with TTFont(BytesIO(datos),recalcTimestamp=False) as f:
            cmap=set(f.getBestCmap() or {})
            if not cmap.intersection(range(65,123)):raise ValueError('Sin caracteres latinos')
            if 'fvar' in f:raise ValueError('Variable')
            nombre=f['name'].getBestFamilyName()
            if not nombre:raise ValueError('Sin nombre')
        ruta_licencia=prefijo+version+'/LICENSE'
        texto,ver=leer(ruta_licencia,125_000)
        if b'license' not in texto.lower() or b'<html' in texto.lower() or len(texto)<500:raise ValueError('Sin licencia')
        if ver and ver!=version:raise ValueError('Versiones divergentes')
        obj=dict(id=ident,family=item['family'],family_file=nombre,tipo=item['type'],license=item['license'],
                 version=version,url=url.replace('@latest/','@'+version+'/'),url_licencia=ruta_licencia,
                 sha256=sha(datos),sha256_licencia=sha(texto),bytes=len(datos)+len(texto))
        carpeta.mkdir(exist_ok=True)
        guardar(archivo,datos)
        guardar(licencia,texto)
        grabar(ficha,obj)
        return obj
    except Exception as e:return dict(id=ident,error=type(e).__name__+': '+str(e))

def main():
    ini=time.perf_counter()
    BASE.mkdir(parents=True,exist_ok=True)
    lista=BASE/'fontsource.json'
    if not lista.exists():guardar(lista,leer(URL,3_000_000)[0])
    f=json.loads(lista.read_text(encoding='utf8'))
    ofertas=[x for x in f if x['license'] in ('OFL-1.1','Apache-2.0','UFL-1.0','MIT','CC0-1.0','Unlicense')
             and 400 in x['weights'] and 'normal' in x['styles'] and 'latin' in x['subsets']]
    print('Candidatas',len(ofertas),flush=True)
    buenas=[]
    malas=[]
    with cf.ThreadPoolExecutor(max_workers=6) as pool:
        for k,r in enumerate(pool.map(importar,ofertas),1):
            (malas if 'error' in r else buenas).append(r)
            if k%100==0 or k==len(ofertas):
                print('Examinadas',k,'válidas',len(buenas),'fallos',len(malas),'segundos',round(time.perf_counter()-ini,2),flush=True)
                grabar(BASE/'pendientes.json',malas)
                grabar(BASE/'progreso.json',buenas)
    if buenas:grabar(BASE/'indice.json',buenas)
    print('Bytes de fuentes y licencias',sum(i['bytes'] for i in buenas),flush=True)

if __name__=='__main__':main()
