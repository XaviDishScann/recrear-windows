"""Pesos de D-FINE para tablas. La instalación es explícita, el taller funciona sin red."""
from functools import lru_cache
from hashlib import sha256
from rutas import PROGRAMA
import urllib.request
from tablas_estructura import SHA, URL

DESTINO=PROGRAMA/'modelos'
PESOS={
    'base':('https://huggingface.co/tinylens/table-structure-detector-base/resolve/'
            '82e41789191c92ec9c707966929a8a12460f87c6/onnx/model_quantized.onnx',
            '06192e11df13c9c6f8601fa68fd7f8e1af684b5e366a3c49a8b8d20423745ed0'),
    'small':(URL,SHA),
}


def confianza_franjas(detecciones,factor=1.5):
    """Ajuste fijado en validación para las columnas y filas de D-FINE Small."""
    ajustadas=detecciones.copy()
    p=detecciones[:,1:3]
    ajustadas[:,1:3]=p*factor/(1-p+p*factor)
    return ajustadas


def _calibrada(sesion):
    def ejecutar(entradas):
        q=sesion(entradas)
        return {'scores':confianza_franjas(q['scores'][0])[None], 'boxes':q['boxes']}
    return ejecutar


def instalar():
    DESTINO.mkdir(parents=True,exist_ok=True)
    for variante,(url,firma) in PESOS.items():
        nombre=f'tinylens-{variante}.onnx'
        destino=DESTINO/nombre
        if destino.exists():
            datos=destino.read_bytes()
        else:
            with urllib.request.urlopen(url,timeout=60) as r:
                datos=r.read(16_000_000)
        if sha256(datos).hexdigest()!=firma:raise ValueError('Pesos de tabla no reconocidos')
        if not destino.exists():destino.write_bytes(datos)
        ficha=DESTINO/f'README-tinylens-{variante}.md'
        if not ficha.exists():
            with urllib.request.urlopen(url.split('/onnx/')[0]+'/README.md',timeout=30) as r:
                ficha.write_bytes(r.read(150_000))
    licencia=DESTINO/'LICENSE-tinylens-Apache-2.0.txt'
    if not licencia.exists():
        with urllib.request.urlopen('https://www.apache.org/licenses/LICENSE-2.0.txt',timeout=30) as r:
            datos=r.read(20_000)
        assert b'Apache License' in datos and b'END OF TERMS AND CONDITIONS' in datos
        licencia.write_bytes(datos)


@lru_cache(maxsize=2)
def sesion_tabla(variante):
    import onnxruntime as ort
    ruta=DESTINO/f'tinylens-{variante}.onnx'
    if not ruta.exists() or sha256(ruta.read_bytes()).hexdigest()!=PESOS[variante][1]:
        raise ValueError('Falta el modelo local de tablas o está dañado. Prueba con «Solo cuadrícula».')
    if variante=='small':
        # El acelerador aislado usa los mismos pesos que el lector portátil.
        from tablas_estructura import motor,MODELO
        if MODELO.is_file():
            try:return _calibrada(motor(3))
            except (ImportError,RuntimeError,OSError):pass
    config=ort.SessionOptions()
    config.intra_op_num_threads=3
    config.inter_op_num_threads=1
    config.execution_mode=ort.ExecutionMode.ORT_SEQUENTIAL
    config.add_session_config_entry('session.intra_op.allow_spinning','0')
    sesion=ort.InferenceSession(str(ruta),config,providers=['CPUExecutionProvider'])
    def procesar(entradas):
        scores,boxes=sesion.run(['scores','boxes'],{'pixel_values':entradas[0]})
        return {'scores':scores,'boxes':boxes}
    return _calibrada(procesar) if variante=='small' else procesar


if __name__=='__main__':instalar()
