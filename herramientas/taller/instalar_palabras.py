"""Instala PARSeq y CLIP4STR para el selector de palabras.

Se ejecuta expresamente al preparar los lectores de escenas, nunca al abrirlos.
La primera instalación descarga unos 730 MB y necesita varios GB temporales.
El conversor ONNX se instala en un entorno desechable separado del Taller.
Las instalaciones completas se comprueban sin conexión.
"""
from hashlib import file_digest
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import venv

from recursos import BASE, recibir

CARPETA = Path(__file__).resolve().parent
PESOS = json.loads((CARPETA / 'pesos-origen.json').read_bytes())
ORIGEN = {
    'parseq-small': ('baudm/parseq-small', 'a1526c3d63740e460153987f9aaf6b86aa199dc1',
                     'pytorch_model.bin', 'convertir_parseq.py'),
    'CLIP4STR-B-STR': ('tysirai/CLIP4STR-B-STR', '75f410880f71539368cf7f3ec4cc4fd94d7bcdc1',
                      'model.safetensors', 'convertir_clip.py'),
}
TOKENIZADOR = 'https://huggingface.co/openai/clip-vit-base-patch16/resolve/57c216476eefef5ab752ec549e440a49ae4ae5f3/'
LICENCIAS = {
    'LICENSE.txt': 'https://www.apache.org/licenses/LICENSE-2.0.txt',
    'LICENSE-CLIP': 'https://raw.githubusercontent.com/openai/CLIP/main/LICENSE',
}


def valido(p, n, firma):
    if not p.is_file() or p.stat().st_size != n:
        return False
    with p.open('rb') as f:
        return file_digest(f, 'sha256').hexdigest() == firma


def convertir_en_temporal(tmp):
    venv.EnvBuilder(with_pip=True).create(tmp)
    python = tmp / ('Scripts/python.exe' if sys.platform == 'win32' else 'bin/python')
    subprocess.run([str(python), '-m', 'pip', 'install', '--only-binary=:all:',
                    'onnx==1.17.0', 'numpy==2.5.5', 'protobuf==7.37.1'], check=True)
    return python


def instalar():
    destino = BASE / 'palabras/modelos'
    destino.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=destino, prefix='convertir-') as temporal:
        temporal = Path(temporal)
        python = None
        for modelo, (repo, rev, entrada, script) in ORIGEN.items():
            sub = Path('palabras/modelos') / modelo
            carpeta = BASE / sub
            carpeta.mkdir(exist_ok=True)
            descargas = {}
            salidas = {}
            for ruta, firma in PESOS.items():
                if Path(ruta).parent != sub:
                    continue
                nombre = Path(ruta).name
                (salidas if nombre.endswith('.onnx') else descargas)[nombre] = firma
            convertir = any(not valido(carpeta / n, *s) for n, s in salidas.items())
            for nombre, firma in descargas.items():
                if nombre == entrada and not convertir:
                    continue
                archivo = (temporal if nombre == entrada else carpeta) / nombre
                url = f'https://huggingface.co/{repo}/resolve/{rev}/{nombre}'
                if nombre in ('merges.txt', 'vocab.json'):
                    url = TOKENIZADOR + nombre
                if not recibir(LICENCIAS.get(nombre, url), archivo, *firma):
                    raise OSError(f'No se pudo verificar {modelo}/{nombre}.')
            if convertir:
                if python is None:
                    python = convertir_en_temporal(temporal / 'venv')
                subprocess.run([str(python), '-X', 'utf8', '-B', str(CARPETA / script),
                                str(temporal)], check=True)
                for nombre, firma in salidas.items():
                    if not valido(temporal / nombre, *firma):
                        raise ValueError(f'La conversión no coincide con {modelo}/{nombre}.')
                for nombre in salidas:
                    (temporal / nombre).replace(carpeta / nombre)
            print(f'{modelo} verificado.', flush=True)


if __name__ == '__main__':
    instalar()
