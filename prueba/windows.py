"""Prueba de calidad de Recrear contra su línea base.
Uso: python prueba/windows.py CARPETA_BINARIOS SALIDA [--nueva-base] [--exigir-avx2]

Compara los SVG de la CPU básica y AVX2, nota de las formas, tamaño y tiempo. Comprueba además
Precisión máxima (0 píxeles distintos en lienzo y SVG, coste de corrección) y el paquete editable.
GitHub Actions exige las dos CPU. En un equipo sin AVX2 se informa de la comparación no medida.
--nueva-base escribe una referencia completa solo si pasan las pruebas, tras verificar una mejora.
"""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import subprocess
import sys
import time
import zipfile

EXE = ".exe" if os.name == "nt" else ""
AQUI = Path(__file__).resolve().parent
PM = ["openmoji_castillo.png", "openmoji_cerebro.png", "openmoji_tortuga_contorno.png"]
ESPERADOS = ["recreacion.svg", "recreacion.html", "recrear_cairo.py", "plantilla.json", "escena.json", "recreacion-limpia.svg"]


def validar_medida(grupo, m):
    def entero(k):
        return type(m.get(k)) is int and m[k] >= 0

    def numero(k):
        return type(m.get(k)) in (int, float) and math.isfinite(m[k]) and m[k] >= 0

    if not isinstance(m, dict) or not entero("svg_bytes") or m["svg_bytes"] == 0 or not numero("segundos"):
        return False
    if grupo == "recrear":
        return numero("nota") and m["nota"] <= 100 and entero("piezas")
    return entero("malos") and entero("pixeles")


def cargar_base(ruta, imgs, nueva):
    if len(imgs) < 14 or not set(PM).issubset(imgs):
        raise ValueError("faltan imágenes obligatorias de la prueba")
    if nueva and not ruta.exists():
        return {"recrear": {}, "precision_maxima": {}}
    base = json.loads(ruta.read_text(encoding="utf-8"))
    for grupo, nombres in (("recrear", imgs), ("precision_maxima", PM)):
        casos = base[grupo]
        if not isinstance(casos, dict) or set(casos) - set(nombres) or (not nueva and set(casos) != set(nombres)):
            raise ValueError(f"la línea base de {grupo} no corresponde a la lista de imágenes")
        for nombre, m in casos.items():
            if not validar_medida(grupo, m):
                raise ValueError(f"medición de referencia incompleta en {grupo} {nombre}")
    return base


def correr(binarios, prog, img, out, basica=False):
    # La variable, incluso vacía, fuerza la ruta básica. Que no se herede por accidente en el primer pase.
    entorno = os.environ.copy()
    entorno.pop("RECREAR_CPU_BASICA", None)
    if basica:
        entorno["RECREAR_CPU_BASICA"] = "1"
    out.unlink(missing_ok=True)
    t = time.perf_counter()
    p = subprocess.run([binarios / (prog + EXE), img, out], capture_output=True, text=True, timeout=3600,
                       encoding="utf-8", errors="replace", env=entorno)
    s = time.perf_counter() - t
    if p.returncode or not out.is_file() or not out.stat().st_size:
        raise ValueError(f"{prog} sin salida válida, código {p.returncode} {p.stderr[-300:]}")
    if prog == "recrear_zip":
        return {}
    info = json.loads(p.stdout.strip().splitlines()[-1] if p.stdout.strip() else "{}")
    if not isinstance(info, dict):
        raise ValueError(f"{prog} no devolvió mediciones")
    info.update(svg_bytes=out.stat().st_size, segundos=round(s, 2))
    return info


def comprobar_cpu(actual, basica, exigir):
    if basica != "x86-64":
        raise ValueError(f"la versión básica informó {basica}")
    if actual == "avx2":
        return True
    if exigir or actual != "x86-64":
        raise ValueError(f"se esperaba AVX2 y se ejecutó {actual}")
    return False


def comparar(grupo, m, b):
    if not validar_medida(grupo, m):
        raise ValueError("medición incompleta o fuera de rango")
    if not b:
        return "NUEVA"
    if grupo == "recrear":
        if m["nota"] < b["nota"] - 1e-9:
            raise ValueError(f"nota de formas {b['nota']} → {m['nota']}")
        if m["svg_bytes"] > b["svg_bytes"] * 1.10:
            raise ValueError(f"SVG de {b['svg_bytes']} → {m['svg_bytes']} bytes")
        mejor = m["nota"] > b["nota"] + 1e-9
        margen = 5
    else:
        if m["pixeles"] > b["pixeles"]:
            raise ValueError(f"píxeles corregidos {b['pixeles']} → {m['pixeles']}")
        mejor = m["pixeles"] < b["pixeles"]
        margen = 10
    if m["segundos"] > 3 * b["segundos"] + margen:
        raise ValueError(f"tiempo de {b['segundos']} → {m['segundos']} s")
    return "MEJOR" if mejor else "OK"


def paquete(binarios, sal):
    salida = sal / "openmoji_castillo-recreacion.zip"
    correr(binarios, "recrear_zip", AQUI / "imagenes" / PM[0], salida)
    with zipfile.ZipFile(salida) as z:
        return (sorted(z.namelist()) == sorted(ESPERADOS) and all(z.read(n) for n in ESPERADOS)
                and z.read("recreacion.svg") == (sal / (PM[0] + ".svg")).read_bytes())


def main(binarios, sal, nueva_base, exigir):
    sal.mkdir(parents=True, exist_ok=True)
    informe = sal / "resultados.json"
    informe.unlink(missing_ok=True)
    ruta = AQUI / "linea-base.json"
    imgs = sorted(p.name for p in (AQUI / "imagenes").iterdir() if p.is_file() and p.suffix.lower() in (".png", ".jpg", ".jpeg"))
    base = cargar_base(ruta, imgs, nueva_base)
    if exigir and not (binarios / ("recrear-avx2" + EXE)).is_file():
        raise ValueError("falta el binario recrear-avx2")
    fallos, filas, nueva = [], [], {"recrear": {}, "precision_maxima": {}}
    avx = iguales = 0
    for grupo, nombres in (("recrear", imgs), ("precision_maxima", PM)):
        for img in nombres:
            fila = {"prueba": grupo, "imagen": img, "estado": "FALLO"}
            filas.append(fila)
            orig = AQUI / "imagenes" / img
            try:
                if grupo == "recrear":
                    out = sal / (img + ".svg")
                    otro = sal / (img + ".basica.svg")
                    info = correr(binarios, "recrear", orig, out)
                    basica = correr(binarios, "recrear", orig, otro, basica=True)
                    fila["cpu"] = info.get("cpu")
                    fila["svg_sha256"] = hashlib.sha256(out.read_bytes()).hexdigest()
                    fila["basica_sha256"] = hashlib.sha256(otro.read_bytes()).hexdigest()
                    medida = comprobar_cpu(fila["cpu"], basica.get("cpu"), exigir)
                    avx += medida
                    if fila["svg_sha256"] != fila["basica_sha256"]:
                        raise ValueError("los SVG de las dos ejecuciones no coinciden")
                    iguales += medida
                    campos = ("nota", "piezas")
                else:
                    info = correr(binarios, "recrear_pm", orig, sal / (img + ".pm.svg"))
                    fila.update({k: info.get(k) for k in ("nota_despues", "quedan", "quedan_svg")})
                    if (info.get("nota_despues") != 100 or info.get("quedan") != 0 or info.get("quedan_svg") != 0
                            or info.get("parado") is not False):
                        raise ValueError("precisión máxima interrumpida o con píxeles distintos")
                    campos = ("malos", "pixeles")
                m = {k: info.get(k) for k in (*campos, "svg_bytes", "segundos")}
                fila.update(m)
                vieja = base[grupo].get(img)
                fila["estado"] = comparar(grupo, m, None if nueva_base else vieja)
                nueva[grupo][img] = m
                clave = "nota" if grupo == "recrear" else "pixeles"
                print(fila["estado"], grupo, img, clave, m[clave], f"(base {vieja[clave]})" if vieja else "(sin base)",
                      f"{m['svg_bytes']} B", f"{m['segundos']} s", fila.get("cpu", "0 px distintos"), flush=True)
            except (OSError, ValueError, subprocess.SubprocessError) as e:
                fila["error"] = str(e)
                fallos.append(f"{grupo} {img}")
                print("FALLO", grupo, img, e, flush=True)

    try:
        zok = paquete(binarios, sal)
    except (OSError, ValueError, subprocess.SubprocessError, zipfile.BadZipFile) as e:
        print("Error de paquete", e)
        zok = False
    print("OK" if zok else "FALLO", "paquete editable (.zip)")
    if not zok:
        fallos.append("zip")

    if nueva_base and not fallos:
        tmp = ruta.with_suffix(".json.tmp")
        tmp.write_text(json.dumps(nueva, ensure_ascii=False, indent=1), encoding="utf-8")
        tmp.replace(ruta)
        print("línea base escrita en", ruta)
    print("Determinismo AVX2/básica", f"{iguales} iguales de {avx} comparaciones" if avx else "NO MEDIDO",
          f"({len(imgs)} previstas)")
    total = len(imgs) + len(PM) + 1
    res = {"sistema": platform.platform(), "procesador": platform.processor(), "hilos": os.cpu_count(),
           "pruebas": total, "fallos": fallos, "filas": filas, "zip": zok,
           "avx2": {"previstas": len(imgs), "comparadas": avx, "iguales": iguales, "exigida": exigir}}
    informe.write_text(json.dumps(res, ensure_ascii=False, indent=1), encoding="utf-8")
    print(f"{total - len(fallos)} de {total} bien")
    return bool(fallos)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binarios", type=Path)
    parser.add_argument("salida", type=Path)
    parser.add_argument("--nueva-base", action="store_true")
    parser.add_argument("--exigir-avx2", action="store_true")
    args = parser.parse_args()
    try:
        sys.exit(main(args.binarios, args.salida, args.nueva_base, args.exigir_avx2 or os.getenv("GITHUB_ACTIONS") == "true"))
    except (OSError, ValueError, KeyError) as e:
        sys.exit(f"FALLO de preparación: {e}")
