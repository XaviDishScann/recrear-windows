"""Copia en memoria sin instrucciones TrueType, solo para un fallo de FreeType."""
from io import BytesIO
from fontTools.ttLib import TTFont
from PIL import ImageFont

def sin_instrucciones(f):
    entrada=getattr(f,'font_bytes',None)
    with TTFont(BytesIO(entrada) if entrada else f.path,recalcTimestamp=False) as tt:
        if 'glyf' not in tt:raise OSError('No es una fuente de contornos TrueType')
        tt['glyf'].removeHinting()
        for tabla in ('fpgm','prep','cvt ','hdmx','VDMX','LTSH'):
            if tabla in tt:del tt[tabla]
        tt.flavor=None
        salida=BytesIO()
        tt.save(salida)
    return ImageFont.truetype(BytesIO(salida.getvalue()),f.size,layout_engine=f.layout_engine)

def pintar_seguro(dibujar,f,*args):
    try:return dibujar(f,*args)
    except OSError as ex:
        if 'execution context too long' not in str(ex).lower():raise
    return dibujar(sin_instrucciones(f),*args)
