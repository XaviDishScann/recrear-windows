"""Recalcula por píxel la comparación del editor con la imagen oculta."""
import argparse
import csv
from pathlib import Path

AQUI = Path(__file__).resolve().parent
COLUMNAS = "version motor grupo caso dentro exactos hasta_8 suma_absoluta cambios_fuera fuera_gama".split()
CLASES = ("tinta", "teselas", "radial", "rampa", "ruido", "natural")
VERSIONES = ("base", "candidata")
MOTORES = ("parches", "red")
PANEL = "diagonal compuesto bandas rejilla mosaico radial desfase grano hombre pajaro".split()


def esperados():
    for version in VERSIONES:
        for motor in MOTORES:
            for nombre in PANEL:
                yield (version, motor, "dificil", nombre), 4216
            for grupo in CLASES:
                for i, n in enumerate([2867, 3894, 3080, 4189]):
                    yield (version, motor, grupo, str(i)), n
        for grupo in ("gris", "virado"):
            for i in range(4):
                yield (version, "red", grupo, str(i)), 3445


def leer(ruta):
    datos = ruta.read_text(encoding="utf8")
    if "test result: ok." not in datos or "FAILED" in datos:
        raise ValueError(f"Ejecución incompleta en {ruta}")
    for linea in datos.splitlines():
        campos = linea.split("\t")
        if campos[0] == "MEDIDA":
            _, _, caso, n, e, t, s, _, _, f = campos
            yield "dificil", caso.removeprefix("zona_"), n, e, t, s, f, "-"
        elif campos[0] == "RESERVA":
            yield (*campos[1:], "-")
        elif campos[0] == "TINTA":
            _, caso, tinta, n, e, t, s, ajenos = campos
            yield {"0": "gris", "1": "virado"}[tinta], caso, n, e, t, s, "0", ajenos


def importar(dir_base, dir_candidata):
    # El panel anterior a esta iteración se mantiene versionado en la rama.
    with (AQUI.parents[1] / "relleno-dificil" / "resultados.tsv").open(encoding="utf8") as f:
        for etapa, motor, caso, n, e, t, s, _, _, fuera in list(csv.reader(f, delimiter="\t"))[1:]:
            if etapa == "actual":
                yield "base", motor, "dificil", caso.removeprefix("zona_"), n, e, t, s, fuera, "-"
    for version, directorio in zip(VERSIONES, (dir_base, dir_candidata)):
        for motor, sufijo in zip(MOTORES, ("1", "0")):
            pruebas = ["r" + sufijo]
            if version == "candidata":
                pruebas.append("d" + sufijo)
            if motor == "red":
                pruebas.append("t0")
            for prueba in pruebas:
                for fila in leer(directorio / prueba):
                    yield (version, motor, *fila)


def verificar(filas):
    faltan = dict(esperados())
    datos = {}
    for version, motor, grupo, caso, *valores in filas:
        llave = version, motor, grupo, caso
        if llave not in faltan:
            raise ValueError(f"Caso duplicado o desconocido {llave}")
        if len(valores) != 6:
            raise ValueError(f"Número de campos incorrecto {llave}")
        n, e, t, s, f = map(int, valores[:5])
        gama = grupo in ("gris", "virado")
        ajenos = int(valores[5]) if gama else 0
        if not (n == faltan.pop(llave) and 0 <= e <= t <= n
                and n-e + 8*(n-t) <= s <= 765*(n-t) + 24*(t-e) and f == 0
                and 0 <= ajenos <= n-e and (gama or valores[5] == "-")):
            raise ValueError(f"Caso incompatible {llave}")
        datos[llave] = (n, e, t, s, f, ajenos)
    if faltan:
        raise ValueError(f"Faltan {len(faltan)} casos")
    return datos


def resumir(datos):
    for nombre, grupos in (("difícil", ["dificil"]), ("reserva", CLASES),
                            ("estructuras", CLASES[:4]), ("ruido", ["ruido"]),
                            ("natural", ["natural"]), ("tintas", ["gris", "virado"])):
        for motor in MOTORES:
            for version in VERSIONES:
                seleccion = [fila for (v, m, g, _), fila in datos.items()
                             if v == version and m == motor and g in grupos]
                if not seleccion:
                    continue
                n, e, t, s, f, ajenos = map(sum, zip(*seleccion))
                print(f"{nombre:13} {motor:8} {version:10} {e}/{n} ({100*e/n:.2f} %), "
                      f"±8 {100*t/n:.2f} %, MAE {s/(3*n):.3f}, fuera {f}"
                      + (f", fuera de gama {ajenos}" if nombre == "tintas" else ""))
    for (v, motor, grupo, caso), a in datos.items():
        if v != "base":
            continue
        b = datos["candidata", motor, grupo, caso]
        if b[1] < a[1] or b[2] < a[2] or b[3] > a[3] or b[5] > a[5]:
            print("Revisar", motor, grupo, caso, a, "→", b)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--logs", nargs=2, type=Path, metavar=("BASE", "CANDIDATA"))
    ap.add_argument("--guardar", type=Path)
    args = ap.parse_args()
    if args.logs:
        filas = list(importar(*args.logs))
    else:
        with (AQUI / "resultados.tsv").open(encoding="utf8", newline="") as f:
            lector = csv.reader(f, delimiter="\t")
            if next(lector) != COLUMNAS:
                raise ValueError("Cabecera incorrecta")
            filas = list(lector)
    resumir(verificar(filas))
    if args.guardar:
        with args.guardar.open("w", encoding="utf8", newline="") as f:
            csv.writer(f, delimiter="\t", lineterminator="\n").writerows([COLUMNAS, *sorted(filas)])


if __name__ == "__main__":
    main()
