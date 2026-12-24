"""Verifica el resultado de --autoprueba Ejemplos/Texto.png ... --grosor."""
import argparse
import csv
import io
import json
import xml.etree.ElementTree as ET
from pathlib import Path


def comprobar(condicion, motivo):
    if not condicion:
        raise SystemExit(motivo)


def etiquetas(ruta):
    return {n.tag.rsplit("}", 1)[-1] for n in ET.parse(ruta).iter()}


def repetir_sin_fuentes(directorio, curvas):
    import resvg_py
    from PIL import Image, ImageChops

    with Image.open(directorio / "Inter-405.35.png") as ref:
        rgb = ref.convert("RGB")
    datos = resvg_py.svg_to_bytes(
        svg_path=str(curvas.resolve()), skip_system_fonts=True, background="#ffffff"
    )
    with Image.open(io.BytesIO(datos)) as externo:
        comprobar(externo.size == rgb.size, "El tamaño del SVG difiere del PNG.")
        delta = ImageChops.difference(rgb, externo.convert("RGB"))
    r, g, b = delta.split()
    dif = ImageChops.lighter(ImageChops.lighter(r, g), b)
    n = sum(dif.histogram()[1:])
    print(f"Inter 405,35 en resvg sin fuentes del sistema. {n} píxeles RGB distintos.")
    comprobar(n == 0, "La copia en curvas difiere del PNG al reabrirla sin fuentes.")


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("carpeta", type=Path)
    cli.add_argument("--sin-fuentes", action="store_true", help="Requiere resvg-py y Pillow.")
    cli.add_argument("--exigir-98", action="store_true",
                     help="Exige el 98 % de píxeles RGB idénticos en cada SVG editable.")
    opciones = cli.parse_args()
    d = opciones.carpeta
    estado = json.loads((d / "informe.json").read_text("utf8"))
    comprobar(estado.get("ok") and estado.get("grosor") == 405.35, "Autoprueba incompleta.")
    with (d / "tipografia.csv").open(encoding="utf8", newline="") as f:
        filas = list(csv.DictReader(f))
    casos = {(r["familia"], float(r["peso"])) for r in filas}
    comprobar(len(casos) == len(filas), "Hay casos duplicados en la medición.")
    requeridos = {("Inter", p) for p in (400, 402, 405, 405.35, 700, 701)}
    requeridos.update({("Lato", 395), ("Lato", 405)})
    comprobar(requeridos <= casos, f"Faltan pruebas de {sorted(requeridos - casos)}.")
    curvas = d / "Inter-405.35-curvas.svg"
    tipos = etiquetas(curvas)
    comprobar("text" in etiquetas(d / "Inter-405.35.svg"), "El SVG editable perdió el texto.")
    comprobar("path" in tipos and tipos.isdisjoint({"text", "tspan", "image", "foreignObject"})
              and "@font-face" not in curvas.read_text("utf8"), "La copia no es autónoma.")
    errores = [(r["familia"], r["peso"], r["curvas_rgb"]) for r in filas
               if int(r["curvas_rgb"]) or int(r["maximo_curvas"])]
    print(f"Coincidencia exacta en curvas en {len(filas) - len(errores)} de {len(filas)} casos.")
    peor = max(filas, key=lambda r: int(r["editable_rgb"]))
    print(f"Mayor diferencia en texto editable de la serie en {peor['familia']} "
          f"{peor['peso']} con {peor['editable_rgb']} píxeles RGB distintos.")
    comprobar(not errores, f"Diferencias en curvas por familia y peso {errores}")
    if opciones.exigir_98:
        total = int(estado["w"]) * int(estado["h"])
        comprobar(total > 0, "Dimensiones del lienzo no válidas.")
        fallos = []
        for fila in filas:
            n = int(fila["editable_rgb"])
            comprobar(0 <= n <= total, "Recuento RGB no válido.")
            if 100 * n > 2 * total:
                fallos.append((fila["familia"], fila["peso"], n))
        print(f"SVG editable con al menos el 98 % exacto en {len(filas) - len(fallos)} de {len(filas)} casos.")
        comprobar(not fallos, f"Por debajo del 98 % por familia, peso y píxeles distintos {fallos}")
    if opciones.sin_fuentes:
        repetir_sin_fuentes(d, curvas)


if __name__ == "__main__":
    main()
