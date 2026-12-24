"""Entrada de Recrear. Sin argumentos abre el visor de evidencia."""

import sys
from multiprocessing import freeze_support
from pathlib import Path


def ejecutar(args):
    if not args:
        from ventana import abrir

        abrir()
        return
    from motor_optico import cargar_imagen, etiquetas, procesar, superficies

    if len(args) == 2:
        im = cargar_imagen(Path(args[0]))
        m, _, _ = superficies(im, registrar=False)
        etiquetas(Path(args[1]), m)
        print("optico", flush=True)
    elif len(args) == 3 and args[0] == "--analizar":
        procesar(Path(args[1]), Path(args[2]), lambda i, t: print(i, t, flush=True))
    else:
        raise ValueError(
            "Uso: optico [entrada.png regiones.png | --analizar entrada.png carpeta-nueva]"
        )


if __name__ == "__main__":
    freeze_support()
    try:
        ejecutar(sys.argv[1:])
    except Exception as exc:
        print(f"{type(exc).__name__}: {exc}", file=sys.stderr)
        raise SystemExit(2)
