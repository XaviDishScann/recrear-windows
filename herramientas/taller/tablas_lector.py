"""Recuento y fusiones para el detector base en el Taller local."""
from functools import lru_cache
from hashlib import sha256
import json
from pathlib import Path

from tablas_acuerdo import aplicar,preparar,_vecindad
from tablas_consistencia import candidatos
from tablas_franjas import seleccionar


@lru_cache(maxsize=2)
def _modelo(nombre,firma):
    ruta=Path(__file__).with_name(nombre)
    raw=ruta.read_bytes()
    if sha256(raw).hexdigest()!=firma:
        raise ValueError('Modelo de tablas dañado. Usa Estructura rápida.')
    return json.loads(raw)


def estructura_final(imagen,y):
    q,filas=preparar(imagen,y)
    if not q['filas']:return q
    fusiones=_modelo('tablas-fusiones.json','40faab071ea65f652961946e33c63217439d9362834fd908672bfa4a12791424')
    franjas=_modelo('tablas-franjas.json','6314a23f25a8636c716c4d3ed31c31261d89363f29d0cdf09123364a89ceec57')
    p=seleccionar(y,q,franjas)
    if (p['filas'],p['columnas'])!=(q['filas'],q['columnas']):
        filas=_vecindad(list(candidatos(imagen,y,p['limites_x'],p['limites_y'])))
    return aplicar(p,filas,fusiones)
