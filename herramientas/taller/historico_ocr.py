"""Transcripción local de una página mediante el ejecutable de Recrear."""
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory


def leer(img, modelo, exe, idioma, filtro=''):
    with TemporaryDirectory(prefix='recrear-ocr-') as tmp:
        pagina = img
        if filtro:
            from historico_limpieza import corregir
            pagina = Path(tmp) / 'pagina.png'
            corregir(img, pagina, filtro)
        respuesta = subprocess.run(
            [str(exe), str(pagina), '0', str(modelo), idioma],
            capture_output=True, timeout=150,
            creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0),
            env=dict(os.environ, RAYON_NUM_THREADS='1', OMP_THREAD_LIMIT='1', RECREAR_SIN_RED='1'),
        )
    if respuesta.returncode:
        raise ValueError('No se pudo leer la imagen. ' + respuesta.stderr.decode('utf8', 'replace')[:125])
    return json.loads(respuesta.stdout)
