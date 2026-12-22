"""Descompresión WOFF2 local mediante la API pública DirectWrite de Windows.

IDWriteFactory5::UnpackFontFile requiere Windows 10 15063 o posterior.
https://learn.microsoft.com/windows/win32/api/dwrite_3/nf-dwrite_3-idwritefactory5-unpackfontfile
La función no carga ni registra la fuente en el sistema.
"""
import ctypes as c
import sys
from uuid import UUID
from functools import lru_cache

Ptr=c.c_void_p
U32=c.c_uint32
U64=c.c_uint64
Hr=c.c_int32
Ref=c.POINTER(Ptr)

def _metodo(obj,indice,res,*argumentos):
    tabla=c.cast(obj,c.POINTER(Ref))[0]
    return c.WINFUNCTYPE(res,Ptr,*argumentos)(tabla[indice])

def _comprobar(hr):
    if hr<0:raise OSError(f'DirectWrite 0x{hr & 0xffffffff:08x}')

@lru_cache(maxsize=1)
def _dll():
    if sys.platform!='win32':raise OSError('DirectWrite solo en Windows')
    dll=c.WinDLL('dwrite.dll',winmode=0x800)  # LOAD_LIBRARY_SEARCH_SYSTEM32
    dll.DWriteCreateFactory.argtypes=(U32,Ptr,Ref)
    dll.DWriteCreateFactory.restype=Hr
    return dll

def descomprimir(datos):
    if datos[:4]!=b'wOF2' or len(datos)>2_000_000:raise ValueError('No es una WOFF2 local')
    iid=c.create_string_buffer(UUID('958DB99A-BE2A-4F09-AF7D-65189803D1D3').bytes_le)
    fabrica=Ptr()
    flujo=Ptr()
    _comprobar(_dll().DWriteCreateFactory(0,iid,c.byref(fabrica)))
    try:
        # IDWriteFactory5::UnpackFontFile, DWRITE_CONTAINER_TYPE_WOFF2.
        unpack=_metodo(fabrica,47,Hr,U32,Ptr,U32,Ref)
        _comprobar(unpack(fabrica,2,datos,len(datos),c.byref(flujo)))
        if not flujo:raise OSError('Flujo de fuente ausente')
        try:
            # IDWriteFontFileStream::GetFileSize / ReadFileFragment / ReleaseFileFragment.
            n=U64()
            _comprobar(_metodo(flujo,5,Hr,c.POINTER(U64))(flujo,c.byref(n)))
            if not 12<=n.value<=10_000_000:raise ValueError('SFNT fuera del intervalo')
            inicio,ctx=Ptr(),Ptr()
            leer=_metodo(flujo,3,Hr,Ref,U64,U64,Ref)
            _comprobar(leer(flujo,c.byref(inicio),0,n,c.byref(ctx)))
            try:
                if not inicio:raise OSError('Fragmento vacío')
                salida=c.string_at(inicio,n.value)
                if salida[:4] not in (b'\0\1\0\0',b'OTTO'):raise ValueError('SFNT no reconocido')
                return salida
            finally:
                _metodo(flujo,4,None,Ptr)(flujo,ctx)
        finally:
            _metodo(flujo,2,U32)(flujo)
    finally:
        _metodo(fabrica,2,U32)(fabrica)
