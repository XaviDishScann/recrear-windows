"""Control de lectura, sustitución y conservación exterior en las cuatro hojas."""
import argparse
import hashlib
import json
from pathlib import Path
import runpy

import numpy as np
from PIL import Image

CASOS = runpy.run_path(str(Path(__file__).with_name("generar.py")))["CASOS"]


def centro_en(caja, celda):
    x, y, xx, yy = caja
    a, b, c, d = celda
    return x < xx and y < yy and a <= (x + xx) / 2 < c and b <= (y + yy) / 2 < d


def lectura(celdas, leidas):
    # Una caja que engloba varias columnas solo puede aportar a una celda.
    encontradas = textos = familias = 0
    for celda in celdas:
        dentro = [l for l in leidas if centro_en(l["caja"], celda["caja"])]
        encontradas += bool(dentro)
        textos += len(dentro) == 1 and dentro[0]["texto"] == celda["texto"]
        familias += len(dentro) == 1 and dentro[0]["fuente"] == celda["familia"]
    return dict(celdas=len(celdas), encontradas=encontradas, texto_exacto=textos, familia_exacta=familias)


def edicion(antes, ideal, resultado, caja, vieja, nueva, tocadas):
    if antes.shape != resultado.shape or antes.shape != ideal.shape:
        raise ValueError("La imagen editada cambió de tamaño")
    x, y, xx, yy = caja
    zona = np.zeros(antes.shape[:2], dtype=bool)
    zona[y:yy, x:xx] = True
    # Se conserva el original fuera de la celda, incluso si en el JPEG ideal
    # la recompresión hubiese afectado a un bloque vecino.
    esperado = antes.copy()
    esperado[zona] = ideal[zona]
    diferencia = lambda a, b: np.abs(a.astype(np.int16) - b.astype(np.int16))
    base = diferencia(antes, esperado)
    actual = diferencia(resultado, esperado)
    cambio = diferencia(resultado, antes).max(axis=2)
    mascara = base.max(axis=2) >= 16
    if not mascara.any() or vieja == nueva:
        raise ValueError("Referencia sin modificación medible")
    tocada = len(tocadas) == 1 and tocadas[0]["ok"] and centro_en(tocadas[0]["caja"], caja)
    sustitucion = (tocada and tocadas[0]["antes"] == vieja and tocadas[0]["despues"] == nueva)
    dentro = int((cambio[mascara] >= 16).sum())
    fuera = int((cambio[~zona] >= 16).sum())
    residual = int(actual[zona].sum())
    original = int(base[zona].sum())
    objetivo_inicial = int(base[mascara].sum())
    objetivo_final = int(actual[mascara].sum())
    mejora = 2 * residual <= original and 2 * objetivo_final <= objetivo_inicial
    valida = bool(sustitucion and dentro > 0 and mejora and fuera == 0)
    return dict(objetivo_localizado=bool(tocada), sustitucion_exacta=bool(sustitucion),
                pixeles_objetivo=int(mascara.sum()), cambios_objetivo=dentro,
                cambios_fuera_16=fuera, cambios_fuera_1=int((cambio[~zona] > 0).sum()),
                error_rgb_inicial=original, error_rgb_final=residual,
                reduccion_error_pct=round(100 * (1 - residual / original), 2),
                error_objetivo_inicial=objetivo_inicial, error_objetivo_final=objetivo_final,
                reduccion_objetivo_pct=round(100 * (1 - objetivo_final / objetivo_inicial), 2),
                pixeles_distintos_al_ideal=int((actual.max(axis=2) > 0).sum()),
                edicion_valida=valida, edicion_1a1=valida and not bool(actual.any()))


def imagen(archivo, firma=None):
    if firma is not None and hashlib.sha256(archivo.read_bytes()).hexdigest() != firma:
        raise ValueError(f"Archivo de referencia alterado {archivo}")
    with Image.open(archivo) as im:
        return np.array(im.convert("RGB"))


def evaluar(datos, salida):
    leer = lambda f: json.loads(f.read_text(encoding="utf-8"))
    muestra = leer(datos / "muestra.json")
    verdad = leer(datos / "verdad.json")
    ids = [c[0] for c in CASOS]
    if [x["image_id"] for x in muestra] != ids or set(verdad) != set(ids):
        raise ValueError("Panel incompleto, duplicado o fuera de orden")
    casos = {}
    for m, (i, _, tam, calidad, ruido, vieja, nueva) in zip(muestra, CASOS, strict=True):
        r = leer(salida / f"{i}.json")
        v = verdad[i]
        celdas = v["celdas"]
        objetivo, = [c for c in celdas if c["objetivo"]]
        if (r["id"] != i or "error" in r or len(celdas) != 20 or objetivo["texto"] != vieja
                or (m["a"], m["b"]) != (vieja, nueva) or r["lineas"] != len(r["leidas"])):
            raise ValueError(f"Fallo de ejecución o referencia incorrecta en {i}")
        ruta = datos / m["archivo"]
        original = imagen(ruta, v["original"])
        ideal = imagen(datos / (i + "_ideal" + ruta.suffix), v["ideal"])
        resultado = imagen(salida / f"{i}_app.png")
        e = edicion(original, ideal, resultado, objetivo["caja"], vieja, nueva, r["tocadas"])
        casos[i] = dict(cuerpo=tam, jpeg=calidad, ruido=ruido,
                        lectura=lectura(celdas, r["leidas"]), edicion=e)
    return casos


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("datos", type=Path)
    cli.add_argument("salida", type=Path)
    args = cli.parse_args()
    print(json.dumps(evaluar(args.datos, args.salida), indent=2))
