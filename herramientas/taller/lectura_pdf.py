"""Lector de página independiente de las pruebas. Preserva el documento original."""
import os
from rutas import PROGRAMA
import re,unicodedata
os.environ.setdefault("TESSDATA_PREFIX",str(PROGRAMA/'tessdata'))
os.environ.setdefault("OMP_THREAD_LIMIT","1")
os.environ.setdefault("OMP_NUM_THREADS","1")
import pymupdf
import pymupdf4llm
from pymupdf4llm.ocr import OCRMode

def limpiar(texto):
    texto=unicodedata.normalize("NFC",texto).translate(str.maketrans(
        {"ﬁ":"fi","ﬀ":"ff","ﬂ":"fl","ﬃ":"ffi","ﬄ":"ffl","\xad":"","\u200b":""}))
    texto=re.sub(r'(?m)^----- (Start|End) of picture text -----[ \t]*$',"",texto)
    texto=re.sub(r'(?<=[^\W\d_])-[ \t]*\n[ \t]*(?=[a-záéíóúüñ])',"",texto)
    return re.sub(r'\n\s*\n\s*\n+',"\n\n",texto).strip()

def pagina(ruta,indice=0,idioma="eng",margenes=False,flujo=False):
    with pymupdf.open(ruta) as doc:
        p=doc[indice]
        nativo=p.get_text()
        ancho,alto=p.rect.width,p.rect.height
        dpi=max(36,min(280,round(3100*72/max(ancho,alto)),int(72*(11e6/max(1,ancho*alto))**.5)))
        if ancho*alto*(dpi/72)**2>16e6:
            raise ValueError("Página demasiado grande para OCR")
        ocr=sum(c.isalnum() for c in nativo)<32 or nativo.count('\ufffd')>max(len(nativo)*.03,2)
        if flujo and not ocr:
            return dict(texto=limpiar(nativo),metodo="orden del PDF",pagina=indice+1,paginas=len(doc),
                        idioma=idioma,margenes=True,dpi=None)
        try:
            texto=pymupdf4llm.to_text(doc,pages=[indice],header=margenes,footer=margenes,
                ocr_dpi=dpi,ocr_language=idioma,use_ocr=OCRMode.FORCE_KEEP_OLD if ocr else OCRMode.NEVER)
            texto=limpiar(texto)
        except Exception:
            if not nativo.strip() and not ocr:raise
            texto=""
        metodo="disposición y OCR" if ocr else "disposición y texto nativo"
        if (not texto or (not ocr and len(texto)<len(nativo.strip())*.32)) and nativo.strip():
            texto=limpiar(nativo)
            metodo="flujo nativo"
        if not texto and ocr:
            tp=p.get_textpage_ocr(language=idioma,dpi=dpi,full=True)
            texto=limpiar(p.get_text(textpage=tp))
            metodo="OCR de página"
        return dict(texto=texto,metodo=metodo,pagina=indice+1,paginas=len(doc),idioma=idioma,
                    margenes=margenes,dpi=dpi if ocr else None)
