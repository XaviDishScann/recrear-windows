"""Descarga local de llama.cpp y pesos públicos GLM-OCR."""
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
from recursos import BASE,recibir
import zipfile, hashlib, json

D=BASE/'olm/modelos/vision'
URL='https://huggingface.co/ggml-org/GLM-OCR-GGUF/resolve/65a42de1148dbed2297e922b5dbc7d9b70c36578/'
BIN='https://github.com/ggml-org/llama.cpp/releases/download/b13599/'
ARCHIVOS=[
    (BIN,'llama-b13599-bin-win-vulkan-x64.zip',31132018,'bd631a954325dc606e0ef02b56497c867284f08fd46d03393036392dd19cb822'),
    (URL,'GLM-OCR-Q8_0.gguf',950433408,'45bc244a6446aff850521dc41f18bc8d7105ad5f0c2c8c28af04e7cc4f4d50b1'),
    (URL,'mmproj-GLM-OCR-Q8_0.gguf',484403648,'9c4b58e33e316ed142eb5dcb41abec3844d3e6e5dc361ffb782c3fa9d175141f')]
GH='https://raw.githubusercontent.com/'
FICHAS={
    'comun':[(GH+'ggml-org/llama.cpp/06a0bf6714f1b4192af5a0e7e777dbedd699f95b/LICENSE',
            'LICENSE-llama.cpp.txt',1078,'94f29bbed6a22c35b992c5c6ebf0e7c92f13b836b90f36f461c9cf2f0f1d010d')],
    'glm':[(URL+'README.md','GLM-OCR-GGUF-README.md',239,
            '1cc36c11b1123837af16a1ba3a45d1fee170f581859df125eec7390a90475fac'),
           ('https://huggingface.co/zai-org/GLM-OCR/resolve/2e85a62840ccac27daa451df36c736c4636b8628/README.md',
            'GLM-OCR-README.md',6795,'172334449c3df98650bc9a42781c254c64c9d466b440e2ca8ce31f99829212b2'),
           (GH+'zai-org/GLM-OCR/0288f96bb9e78cb439883eaa725eeae90bd177c5/LICENSE',
            'LICENSE-GLM-OCR.txt',11338,'7cfe2db2477ee1e98b57ea1d8655aa8c39416022bab61aa4303e09af05495797')]}
def guardar_fichas():
    for link,n,tamano,h in FICHAS['comun']+FICHAS['glm']:
        if not recibir(link,D/n,tamano,h) or digest(D/n)!=h:raise OSError(n)
def digest(path):
    with path.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def ejecutable(nombre):
    return nombre.endswith('.dll') or nombre in ['llama-server.exe','llama-mtmd-cli.exe']
def autenticar():
    """Compara tanto modelos como ejecutables con fuentes de hash fijado."""
    archivos=ARCHIVOS
    for _,nombre,tamano,h in archivos:
        if not (D/nombre).is_file() or (D/nombre).stat().st_size!=tamano or digest(D/nombre)!=h:
            raise ValueError('Reinstala los recursos del lector histórico con historico_modelos.py.')
    with zipfile.ZipFile(D/ARCHIVOS[0][1]) as z:
        esperados={Path(f.filename).name:hashlib.sha256(z.read(f)).hexdigest()
                   for f in z.infolist() if ejecutable(Path(f.filename).name)}
    reales={p.name:digest(p) for p in D.iterdir() if p.suffix.lower() in ('.dll','.exe')}
    if reales!=esperados:raise ValueError('Los archivos del motor histórico han cambiado.')
    return {**reales,**{n:h for _,n,_,h in archivos[1:]}}
def obtener(it):
    url,nombre,n,h=it
    destino=D/nombre
    if not recibir(url+nombre,destino,n,h) or digest(destino)!=h:
        raise OSError(nombre)
    if nombre.endswith('.zip'):
        with zipfile.ZipFile(destino) as z:
            for f in z.infolist():
                filename=Path(f.filename).name
                if ejecutable(filename) or filename.startswith('LICENSE'):
                    datos=z.read(f)
                    if not (D/filename).is_file() or digest(D/filename)!=hashlib.sha256(datos).hexdigest():
                        (D/filename).write_bytes(datos)
    print('verificado',nombre,flush=True)
if __name__=='__main__':
    D.mkdir(exist_ok=True,parents=True)
    with ThreadPoolExecutor(3) as p:list(p.map(obtener,ARCHIVOS))
    arch=autenticar()
    guardar_fichas()
    (D/'huellas.json').write_text(json.dumps(arch,indent=2),'utf8')
