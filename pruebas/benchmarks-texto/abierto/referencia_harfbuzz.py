"""Referencia independiente de glifos y posiciones con la biblioteca nativa HarfBuzz."""
import argparse
import ctypes as ct
from ctypes.util import find_library
from pathlib import Path


class Glifo(ct.Structure):
    _fields_ = [(n, ct.c_uint32) for n in ("gid", "mask", "cluster", "var1", "var2")]


class Posicion(ct.Structure):
    _fields_ = [(n, ct.c_int32) for n in ("dx", "dy", "x", "y", "var")]


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("fuente", type=Path)
    ap.add_argument("salida", type=Path)
    args = ap.parse_args()
    lib = ct.CDLL(find_library("harfbuzz") or "libharfbuzz.so.0")
    ptr, entero, cadena = ct.c_void_p, ct.c_uint, ct.c_char_p

    def funcion(nombre, salida, *tipos):
        f = getattr(lib, "hb_" + nombre)
        f.argtypes = tipos
        f.restype = salida
        return f

    blob = funcion("blob_create_from_file_or_fail", ptr, cadena)(bytes(args.fuente))
    if not blob:
        ap.error("No se puede leer la fuente")
    face = funcion("face_create", ptr, ptr, entero)(blob, 0)
    font = funcion("font_create", ptr, ptr)(face)
    funcion("ot_font_set_funcs", None, ptr)(font)
    print("HarfBuzz", funcion("version_string", cadena)().decode())
    textos = ["ספרים חדשים", "בוקר טוב לכולם", "الكتاب الجديد", "صُنِعَ فِي مِصْر", "سلام", "Oficina AV", "Edición y diseño"]
    with args.salida.open("x", encoding="utf8") as out:
        for s in textos:
            buf = funcion("buffer_create", ptr)()
            u = (ct.c_uint32 * len(s))(*(ord(c) for c in s))
            funcion("buffer_add_utf32", None, ptr, ptr, ct.c_int, entero, ct.c_int)(buf, u, len(s), 0, len(s))
            funcion("buffer_guess_segment_properties", None, ptr)(buf)
            funcion("shape", None, ptr, ptr, ptr, entero)(font, buf, None, 0)
            n = funcion("buffer_get_length", entero, ptr)(buf)
            glifos = funcion("buffer_get_glyph_infos", ct.POINTER(Glifo), ptr, ptr)(buf, None)
            puntos = funcion("buffer_get_glyph_positions", ct.POINTER(Posicion), ptr, ptr)(buf, None)
            x = 0
            for i in range(n):
                g, p = glifos[i], puntos[i]
                if not g.gid:
                    ap.error("La fuente no cubre las frases")
                print(s, g.cluster, g.gid, x, x + p.x, -p.y, p.dx, sep="\t", file=out)
                x += p.dx
            funcion("buffer_destroy", None, ptr)(buf)
    for tipo, obj in (("font", font), ("face", face), ("blob", blob)):
        funcion(tipo + "_destroy", None, ptr)(obj)


if __name__ == "__main__":
    main()
