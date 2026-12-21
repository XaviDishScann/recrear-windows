"""Recreación 1:1 en los dos motores. Uso: python prueba/fase3.py CARPETA_NUCLEO CARPETA_APP SALIDA

El original es el RGBA que abrió la app sobre blanco. Se comprueba el lienzo y, con resvg, el SVG
exportado. Solo el motor fiel dispone además de una simulación interna de las coordenadas del SVG.
El punto de 1×1 debe usar el fondo de corrección. Se registra aparte de las pruebas de los motores.
"""
import json
import os
from pathlib import Path
import struct
import subprocess
import sys

EXE = ".exe" if os.name == "nt" else ""
AQUI = Path(__file__).resolve().parent
CABECERA = "archivo w h motor nota_formas corregidos lienzo svg_app resvg ms svg_bytes aviso".split()
FORMATOS = {
    "castillo.bmp": (240, 240), "castillo.gif": (618, 618), "castillo.ico": (256, 256),
    "castillo.tif": (240, 240), "castillo.webp": (618, 618), "castillo_q80.webp": (618, 618),
    "dibujo.svg": (1280, 800), "documento.pdf": (1652, 2338),
}
PUNTO = "punto_1x1.png"
DIMENSIONES = {**FORMATOS, PUNTO: (1, 1), "castillo_foto.jpg": (618, 618), "patron.psd": (96, 64)}


def muestras(raiz):
    base = json.loads((raiz / "linea-base.json").read_text(encoding="utf-8"))["recrear"]
    imagenes = sorted(p for p in (raiz / "imagenes").iterdir() if p.suffix.lower() in (".png", ".jpg", ".jpeg"))
    if len(base) < 14 or {p.name for p in imagenes} != set(base):
        raise ValueError("el conjunto de imágenes y la línea base deben coincidir y cubrir al menos 14 imágenes")
    imagenes.extend(raiz / "fase3" / f for f in (PUNTO, "castillo_foto.jpg"))
    formatos = sorted(p for p in (raiz / "formatos").iterdir() if p.is_file() and p.suffix != ".py")
    faltan = FORMATOS.keys() - {p.name for p in formatos}
    if faltan:
        raise ValueError(f"faltan formatos de prueba {sorted(faltan)}")
    for p in imagenes + formatos:
        if not p.is_file() or not p.stat().st_size:
            raise ValueError(f"falta la muestra o está vacía {p}")
    return imagenes, formatos


def generar_psd(nucleo, sal):
    """Compuesto PSD RGB de 8 bits, sin compresión. Coteja también la apertura con los píxeles conocidos."""
    w, h = 96, 64
    colores = [(249, 247, 235), (33, 73, 198), (207, 19, 61), (21, 143, 79)]
    pix = [colores[(x >= 61) + 2 * (y >= 25)] for y in range(h) for x in range(w)]
    cab = struct.pack(">4sH6xHIIHH14x", b"8BPS", 1, 3, h, w, 8, 3)
    psd = sal / "patron.psd"
    psd.write_bytes(cab + bytes(c[k] for k in range(3) for c in pix))
    raw = sal / "patron.raw"
    raw.unlink(missing_ok=True)
    subprocess.run([nucleo / ("recrear" + EXE), psd, "--raw", raw, "--solo-abrir"], check=True, timeout=60)
    if raw.read_bytes() != struct.pack("<II", w, h) + b"".join(bytes((*c, 255)) for c in pix):
        raise ValueError("la lectura del PSD cambió el tamaño o el color de un píxel")
    return psd


def verificar(c, motor):
    nombre, w, h, usado, nota, corregidos, lienzo, svg, resvg, ms, tam, aviso = c
    if usado in ("error", "no_abre"):
        return aviso or usado
    esperado = "Ninguno" if nombre == PUNTO else motor.capitalize()
    if usado != esperado:
        return f"se esperaba {esperado}, se usó {usado}"
    try:
        w, h = int(w), int(h)
        medida = DIMENSIONES.get(nombre)
        if min(w, h) <= 0 or (medida and (w, h) != medida):
            return f"tamaño inesperado {w}×{h}"
        if not 0 <= float(nota) <= 100 or not 0 <= int(corregidos) <= w * h or int(ms) < 0 or int(tam) <= 0:
            return "medición fuera de rango"
    except ValueError:
        return "medición incompleta"
    if lienzo != "0" or svg != ("0" if usado == "Fiel" else "-") or resvg != "0":
        return "recreación no exacta o comprobación ausente"
    return ""


def leer_tsv(tsv, rutas, motor):
    filas = [l.split("\t") for l in tsv.read_text(encoding="utf-8").splitlines()]
    if not filas or filas[0] != CABECERA or any(len(c) != len(CABECERA) for c in filas[1:]):
        raise ValueError(f"tabla incompleta en {tsv.name}")
    if [c[0] for c in filas[1:]] != [p.name for p in rutas]:
        raise ValueError(f"las filas no corresponden a las muestras en {tsv.name}")
    resultados = []
    for c, ruta in zip(filas[1:], rutas):
        motivo = verificar(c, motor)
        if not motivo and ruta.suffix.lower() == ".png":
            # Las muestras son PNG sin rotación. Verificar contra IHDR detecta una decodificación
            # a menor resolución aunque la recreación coincida con lo que la app abrió.
            with ruta.open("rb") as f:
                cab = f.read(24)
            if len(cab) != 24 or cab[12:16] != b"IHDR" or struct.unpack(">II", cab[16:]) != (int(c[1]), int(c[2])):
                motivo = "las dimensiones abiertas difieren de la cabecera PNG"
        resultados.append((c, motivo))
    return resultados


def ejecutar(app, sal, rutas, lista, sufijo, motor):
    lista.write_text("".join(f"{p}\n" for p in rutas), encoding="utf-8")
    tsv = sal / f"uno_a_uno{sufijo}.tsv"
    tsv.unlink(missing_ok=True)
    subprocess.run([app / ("prueba_1a1" + EXE), lista, tsv, "exacta", motor], check=True, timeout=7200)
    bien = 0
    for c, motivo in leer_tsv(tsv, rutas, motor):
        print("FALLO" if motivo else "OK   ", "1:1", motor, c[0], "motor usado", c[3],
              "distintos (lienzo, svg, resvg)", c[6:9], f"{c[9]} ms", motivo, flush=True)
        bien += not motivo
    return bien


def main(nucleo, app, sal):
    sal.mkdir(parents=True, exist_ok=True)
    imagenes, formatos = muestras(AQUI)
    formatos.append(generar_psd(nucleo, sal))
    (sal / "lista.txt").write_text("".join(f"{p}\n" for p in imagenes if p.parent.name == "imagenes"), encoding="utf-8")
    bien = 0
    total = 2 * (len(imagenes) + len(formatos))
    for rutas, lista, sufijo in ((formatos, "lista_formatos.txt", "_formatos"), (imagenes, "lista_1a1.txt", "")):
        for motor in ("fiel", "anterior"):
            tabla = sufijo + ("_anterior" if motor == "anterior" else "")
            try:
                bien += ejecutar(app, sal, rutas, sal / lista, tabla, motor)
            except (OSError, ValueError, subprocess.SubprocessError) as e:
                print("FALLO", lista, motor, e)
    print(f"{bien} de {total} correctas (incluye dos aperturas de 1×1 sin motor)")
    return bien != total


if __name__ == "__main__":
    try:
        sys.exit(main(*map(Path, sys.argv[1:4])))
    except (OSError, ValueError, KeyError, subprocess.SubprocessError) as e:
        sys.exit(f"FALLO en las muestras de la fase 3: {e}")
