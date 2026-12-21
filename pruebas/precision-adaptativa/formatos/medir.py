"""Conservación al abrir y al exportar. No descarta las entradas que fallan."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import runpy

import numpy as np
from PIL import Image

DIRECTORIO = Path(__file__).resolve().parent
generar = runpy.run_path(str(DIRECTORIO / "generar.py"))
completa = runpy.run_path(str(DIRECTORIO / "ejecutar.py"))["completa"]
ANCHO, ALTO = generar["ANCHO"], generar["ALTO"]
CALIDADES = generar["CALIDADES"]


def requerir(condicion, detalle):
    if not condicion:
        raise ValueError(detalle)


def rgba(ruta, w, h):
    datos = np.fromfile(ruta, np.uint8)
    requerir(datos.size == w*h*4, f"RGBA incompleto o sobrante en {ruta}")
    return datos.reshape(h, w, 4)


def png(ruta, w, h):
    with Image.open(ruta) as imagen:
        requerir(imagen.format == "PNG" and imagen.size == (w, h), f"PNG inválido en {ruta}")
        return np.array(imagen.convert("RGBA"))


def cambios(a, b):
    requerir(a.shape == b.shape, "Dimensiones distintas")
    return int(np.any(a != b, axis=2).sum())


def comparar_rgb(entrada, referencia, escala):
    """Un borde se anota en el par de vecinos que lo delimita, sin margen geométrico."""
    requerir(entrada.shape == referencia.shape and entrada.shape == (ALTO*escala, ANCHO*escala, 3),
             "Dimensiones distintas a las de referencia")
    original, actual = referencia.astype(np.int16), entrada.astype(np.int16)
    dif = np.abs(actual - original)
    error = dif.max(axis=2)
    tp = fn = fp = 0
    for eje in (0, 1):
        ideal = np.abs(np.diff(original, axis=eje)).max(axis=2) >= 32
        observado = np.abs(np.diff(actual, axis=eje)).max(axis=2) >= 32
        tp += int((ideal & observado).sum())
        fn += int((ideal & ~observado).sum())
        fp += int((~ideal & observado).sum())
    requerir(tp + fn > 0, "Referencia sin bordes")
    # Solo tinta. El blanco entre dígitos no incrementa este acierto.
    caja = np.s_[10*escala:122*escala, 350*escala:675*escala]
    tinta = (original[caja] != generar["PAPEL"]).any(axis=2)
    requerir(tinta.any(), "Referencia sin microtexto")
    return dict(pixeles=int(error.size), exactos=int((error == 0).sum()), hasta_8=int((error <= 8).sum()),
                suma_absoluta=int(dif.sum()), p99=int(np.quantile(error, .99, method="higher")),
                maximo=int(error.max()), bordes_tp=tp, bordes_fp=fp, bordes_fn=fn,
                tinta=int(tinta.sum()), tinta_hasta_8=int((error[caja][tinta] <= 8).sum()))


def huella(archivo):
    return sha256(archivo.read_bytes()).hexdigest()


def medir(origen, salidas):
    filas = []
    lotes = list(generar["lotes"]())
    nombres = {"carta.svg", "carta.pdf", "carta.png"} | {
        f"q{q}.{e}" for q in CALIDADES for e in ("jpg", "jpeg")}
    for carpeta in (origen, salidas):
        requerir(set(p.name for p in carpeta.iterdir()) == {x[0] for x in lotes}, "Series incompletas o ajenas")
    for lote, serie, escala in lotes:
        dir_in, dir_out = origen / lote, salidas / lote
        w, h = ANCHO * escala, ALTO * escala
        requerir(set(p.name for p in dir_in.iterdir()) == nombres | {"referencia.npy"}, f"Entradas de {lote}")
        requerir(set(p.name for p in dir_out.iterdir()) == nombres, f"Salidas de {lote}")
        verdad = np.load(dir_in / "referencia.npy", allow_pickle=False)
        requerir(verdad.dtype == np.uint8 and verdad.shape == (h, w, 3), "Referencia inválida")
        requerir(np.array_equal(verdad, png(dir_in / "carta.png", w, h)[:, :, :3]), "PNG inicial alterado")
        for q in CALIDADES:
            par = [f"q{q}.{ext}" for ext in ("jpeg", "jpg")]
            requerir(len({huella(dir_in / n) for n in par}) == 1, f"Par JPEG desigual en {lote}")
            requerir(len({huella(dir_out / n / "entrada.rgba") for n in par}) == 1, f"Apertura por sufijo en {lote}")
        for imagen in sorted(nombres):
            archivo = dir_in / imagen
            resultado = dir_out / imagen
            campos = (resultado / "resumen.tsv").read_text(encoding="utf-8").strip().split("\t")
            requerir(len(campos) == (6 if completa(archivo) else 3), f"Faltan resultados en {resultado}")
            requerir(tuple(map(int, campos[:2])) == (w, h), f"Tamaño alterado en {resultado}")
            entrada = rgba(resultado / "entrada.rgba", w, h)
            requerir((entrada[:, :, 3] == 255).all(), f"Alfa alterado en {resultado}")
            fila = dict(serie=serie, escala=escala, archivo=imagen, sha256=huella(archivo),
                        fuente=comparar_rgb(entrada[:, :, :3], verdad, escala))
            if completa(archivo):
                nota, corregidos, piezas = float(campos[3]), int(campos[4]), int(campos[5])
                requerir(0 <= nota <= 100 and 0 <= corregidos <= w*h and piezas > 0, "Medida inválida")
                requerir((resultado / "exportado.svg").stat().st_size > 0, "Sin SVG")
                fila["exportacion"] = dict(
                    lienzo=cambios(entrada, rgba(resultado / "lienzo.rgba", w, h)),
                    png=cambios(entrada, png(resultado / "exportado.png", w, h)),
                    resvg=cambios(entrada, rgba(resultado / "resvg.rgba", w, h)),
                    formas_pct=round(nota, 6), corregidos=corregidos, piezas=piezas)
            filas.append(fila)
    return filas


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("origen", type=Path)
    parser.add_argument("salida", type=Path)
    args = parser.parse_args()
    filas = medir(args.origen, args.salida)
    print(json.dumps(filas, indent=2))
    if any(f["exportacion"][k] for f in filas if "exportacion" in f for k in ("lienzo", "png", "resvg")):
        raise SystemExit("La recreación difiere del RGBA abierto")
