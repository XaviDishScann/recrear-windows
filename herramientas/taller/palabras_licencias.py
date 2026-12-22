"""Verifica artefactos locales del lector sin internet ni datos del usuario."""
from pathlib import Path
import hashlib,json

ROOT=Path(__file__).resolve().parents[2]
MODELOS=ROOT/'salida/recursos/palabras/modelos'

def huella(ruta):
    with ruta.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()

def generar():
    archivos=[]
    for nombre in ['parseq-small','CLIP4STR-B-STR']:
        folder=MODELOS/nombre
        for p in sorted(folder.iterdir()):
            if p.suffix in ('.onnx','.json','.txt','.md') or p.name.startswith('LICENSE'):
                archivos.append(dict(ruta=p.relative_to(MODELOS).as_posix(),sha256=huella(p),bytes=p.stat().st_size))
    indicaciones=dict(
        titulo='Lectura local de palabras impresas',
        interfaz='herramientas/taller/libros_selector.py',
        modelos=[
            dict(modelo='PARSeq',obra='Bautista y Atienza, 2022',fuente='https://huggingface.co/baudm/parseq-small/tree/a1526c3d63740e460153987f9aaf6b86aa199dc1',
                 licencia='parseq-small/LICENSE.txt',cambio='Conversión local a dos grafos ONNX con reutilización de las proyecciones de imagen.'),
            dict(modelo='CLIP4STR-B',obra='Zhao y colaboradores, 2023',fuente='https://huggingface.co/tysirai/CLIP4STR-B-STR/tree/75f410880f71539368cf7f3ec4cc4fd94d7bcdc1',
                 licencia='CLIP4STR-B-STR/LICENSE',cambio='Conversión local a seis grafos ONNX para lectura visual y revisión cruzada.'),
            dict(modelo='Tokenizador de CLIP',fuente='https://huggingface.co/openai/clip-vit-base-patch16/tree/57c216476eefef5ab752ec549e440a49ae4ae5f3',
                 licencia='CLIP4STR-B-STR/LICENSE-CLIP',cambio='Se usa únicamente para codificar la hipótesis generada por la propia red.')],
        alcance='Los modelos de escenas reconocen 94 caracteres ASCII. Para tildes y ñ se conserva el modo de ocho vistas.',
        archivos=archivos)
    destino=MODELOS/'componentes.json'
    if destino.exists():assert json.loads(destino.read_bytes())==indicaciones
    else:destino.write_text(json.dumps(indicaciones,ensure_ascii=False,indent=2),'utf8')
    print('Comprobados',len(archivos),'archivos del lector.')

if __name__=='__main__':generar()
