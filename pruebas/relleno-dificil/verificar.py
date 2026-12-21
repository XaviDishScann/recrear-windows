"""Valida la muestra completa y agrega por píxel. Sin dependencias externas."""
import argparse
import csv
import math
from pathlib import Path

ARCHIVO = Path(__file__).with_name("resultados.tsv")
COLUMNAS = "etapa motor caso dentro exactos hasta_8 suma_absoluta suma_cuadrados fuera cambios_fuera".split()
ZONAS = "diagonal compuesto bandas rejilla mosaico radial desfase grano hombre pajaro".split()
MASCARAS = {"titulo": 1461, "manuscrito": 2244, "silueta": 4303}
MOTORES = ("parches", "red")
ESPERADOS = {
    (etapa, motor, "zona_" + zona): 4216
    for etapa in ("base", "actual") for motor in MOTORES for zona in ZONAS
}
ESPERADOS.update({
    ("motor", motor, f"foto_{foto}_{forma}"): n
    for motor in (*MOTORES, "armonico")
    for foto in ("hombre_160", "pajaro_214", "hombre_218", "pajaro_139")
    for forma, n in MASCARAS.items()
})


def cargar(ruta):
    with ruta.open(encoding="utf-8", newline="") as f:
        filas = csv.reader(f, delimiter="\t")
        if next(filas) != COLUMNAS:
            raise ValueError("Cabecera distinta")
        return list(filas)


def extraer(rutas, etapa):
    filas = []
    for ruta in rutas:
        texto = ruta.read_text(encoding="utf-8")
        if "test result: ok." not in texto or "FAILED" in texto:
            raise ValueError(f"Pruebas incompletas en {ruta}")
        for linea in texto.splitlines():
            if linea.startswith("MEDIDA\t"):
                _, motor, caso, *datos = linea.split("\t")
                if etapa == "base" and caso.startswith("foto_"):
                    continue
                grupo = "motor" if caso.startswith("foto_") else etapa
                filas.append([grupo, motor, caso, *datos])
    return filas


def verificar(filas):
    datos = {}
    for etapa, motor, caso, *valores in filas:
        clave = (etapa, motor, caso)
        if clave not in ESPERADOS or clave in datos:
            raise ValueError(f"Caso inesperado o duplicado {clave}")
        datos[clave] = tuple(map(int, valores))
        n, exactos, cercanos, error, cuadrados, fuera, cambios = datos[clave]
        if not (n == ESPERADOS[clave] and 0 <= exactos <= cercanos <= n
                and n + fuera == 192**2 and cambios == 0
                and n - exactos <= error <= 765 * (n - exactos)
                and error <= cuadrados <= 255 * error and error**2 <= 3 * n * cuadrados):
            raise ValueError(f"Medición incoherente {clave}")
    faltan = ESPERADOS.keys() - datos.keys()
    if faltan:
        raise ValueError(f"Faltan {len(faltan)} casos {sorted(faltan)}")
    return datos


def resumir(datos):
    for etapa, motor in sorted({(e, m) for e, m, _ in datos}):
        casos = [v for (e, m, _), v in datos.items() if (e, m) == (etapa, motor)]
        n, exactos, cercanos, error, cuadrados, fuera, cambios = map(sum, zip(*casos))
        mae = error / (3 * n)
        psnr = 10 * math.log10(255**2 * 3 * n / cuadrados) if cuadrados else math.inf
        print(f"{etapa:7} {motor:9} {len(casos)} casos, {exactos}/{n} exactos ({100*exactos/n:.2f} %), "
              f"{100*cercanos/n:.2f} % a ±8, MAE {mae:.2f}, PSNR {psnr:.2f} dB, "
              f"{cambios}/{fuera} cambios fuera")
    for motor in MOTORES:
        for zona in ZONAS:
            base, actual = (datos[e, motor, "zona_" + zona] for e in ("base", "actual"))
            if actual[1] < base[1] or actual[2] < base[2] or actual[3] > base[3] or actual[4] > base[4]:
                raise ValueError(f"Regresión en {motor} {zona}")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--actual", nargs=2, type=Path, help="Logs de la prueba nueva sin red y con red")
    p.add_argument("--base", nargs=2, type=Path, help="Logs de Estudio de partida sin red y con red")
    p.add_argument("--salida", type=Path, help="Guardar mediciones validadas en TSV")
    args = p.parse_args()
    guardados = [] if args.actual and args.base else cargar(ARCHIVO)
    filas = extraer(args.base, "base") if args.base else [r for r in guardados if r[0] == "base"]
    filas += extraer(args.actual, "actual") if args.actual else [r for r in guardados if r[0] != "base"]
    datos = verificar(filas)
    resumir(datos)
    if args.salida:
        with args.salida.open("w", encoding="utf-8", newline="") as f:
            tabla = csv.writer(f, delimiter="\t", lineterminator="\n")
            tabla.writerow(COLUMNAS)
            for clave, valores in sorted(datos.items()):
                tabla.writerow([*clave, *valores])


if __name__ == "__main__":
    main()
