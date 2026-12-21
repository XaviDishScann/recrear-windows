"""Compara dos binarios medir_afinando, alternando AB y BA con las mismas imágenes.

Se exige x86-64-v3 (AVX2 y FMA), así como el mismo resultado antes de la corrección.
La ocupación en núcleos es CPU de proceso menos la observación, dividida por el tiempo
real. Incluye las esperas activas. Por sí sola no demuestra una aceleración.
"""
import argparse
import hashlib
import json
import os
import platform
import statistics
import subprocess
from pathlib import Path

CARPETA = Path(__file__).resolve().parent
INVARIANTES = (
    "w", "h", "entrada_rgba_sha256", "formas_svg_sha256", "formas_rgba_sha256",
    "pixeles_antes", "pixeles_afinados_distintos", "corregidos", "probados", "movidos",
)


def huella(ruta):
    return hashlib.sha256(ruta.read_bytes()).hexdigest()


def agregar(tramos):
    real = sum(t["real_ms"] for t in tramos)
    cpu = sum(t["cpu_ms"] for t in tramos)
    return {"real_ms": real, "cpu_ms": cpu, "nucleos_medios": cpu / real if real else None}


def resumir(corridas):
    afinar = [c["afinar"] for c in corridas]
    finales = [c["final"] for c in corridas if c["final"] is not None]
    salida = {
        "mediana_total_ms": statistics.median(c["total_ms"] for c in corridas),
        "suma_afinar": agregar(afinar),
        "mediana_afinar_ms": statistics.median(t["real_ms"] for t in afinar),
        "mediana_afinar_cpu_ms": statistics.median(t["cpu_ms"] for t in afinar),
        "corridas_final_completo": len(finales),
    }
    if len(finales) == len(corridas):
        salida.update(suma_final=agregar(finales),
                      mediana_final_ms=statistics.median(t["real_ms"] for t in finales),
                      mediana_final_cpu_ms=statistics.median(t["cpu_ms"] for t in finales))
    return salida


def comparar(a, imagen, ejecutables):
    repeticiones = {"base": [], "candidata": []}
    errores = []
    referencia = None
    for i in range(a.repeticiones):
        for etiqueta in (list(repeticiones) if i % 2 == 0 else list(reversed(repeticiones))):
            env = dict(os.environ, RAYON_NUM_THREADS=str(a.hilos))
            env.pop("RECREAR_DEPURA_PM", None)
            env.pop("RECREAR_PM_ENTERA", None)
            datos = subprocess.check_output([ejecutables[etiqueta], imagen], env=env, timeout=a.limite)
            c = json.loads(datos)
            prefijo = f"{imagen.name} {etiqueta} {i+1}"
            if not c["avx2_fma"] or c["hilos"] != a.hilos:
                raise RuntimeError(f"{prefijo} sin AVX2/FMA o número de hilos incorrecto")
            if c["restan"] or c["restan_svg"]:
                errores.append(f"{prefijo} no coincide con el original tras corregir")
            if referencia is None:
                referencia = c
            for k in INVARIANTES:
                if c[k] != referencia[k]:
                    errores.append(f"{prefijo} difiere en {k}")
            if [r["tandas"] for r in c["rondas"]] != [r["tandas"] for r in referencia["rondas"]]:
                errores.append(f"{prefijo} distinta cantidad de tandas")
            tramos = [r["final"] for r in c["rondas"] if r["final"] is not None]
            c["final"] = agregar(tramos) if tramos and len(tramos) == len(c["rondas"]) else None
            if c["final"] is None:
                errores.append(f"{prefijo} faltan observaciones del último 20 %")
            repeticiones[etiqueta].append(c)
            print(prefijo, f"afinar {c['afinar']['real_ms']:.1f} ms",
                  f"CPU {c['afinar']['cpu_ms']:.1f} ms", f"tramos {len(tramos)}/{len(c['rondas'])}",
                  f"final {c['final']['real_ms']:.1f} ms" if c["final"] else "final sin medir", flush=True)
    resumen = {k: resumir(v) for k, v in repeticiones.items()}
    for k, v in resumen.items():
        print(k, json.dumps(v, ensure_ascii=False), flush=True)
    return {"imagen": imagen.name, "archivo_sha256": huella(imagen), "resumen": resumen,
            "corridas": repeticiones, "errores": errores}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("base", type=Path)
    p.add_argument("candidata", type=Path)
    p.add_argument("imagenes", type=Path, nargs="*", default=[
        CARPETA / "imagenes" / nombre for nombre in ("controlnet_casa_lineas.png", "openmoji_castillo.png")])
    p.add_argument("--hilos", type=int, default=4)
    p.add_argument("--repeticiones", type=int, default=4)
    p.add_argument("--limite", type=float, default=1800, help="segundos máximos por proceso")
    p.add_argument("--salida", type=Path, required=True)
    a = p.parse_args()
    if a.repeticiones < 2 or a.hilos < 1 or a.limite <= 0:
        p.error("se requieren al menos dos repeticiones, un hilo y un límite positivo")
    ejecutables = {"base": a.base.resolve(), "candidata": a.candidata.resolve()}
    ids = {k: huella(v) for k, v in ejecutables.items()}
    if ids["base"] == ids["candidata"]:
        p.error("los dos ejecutables son idénticos")
    registro = {"sistema": platform.system(), "arquitectura": platform.machine(),
                "hilos": a.hilos, "repeticiones": a.repeticiones, "binarios_sha256": ids,
                "orden": "AB, BA alternados", "intervalo_solicitado_ms": 1, "casos": []}
    for imagen in a.imagenes:
        resultado = comparar(a, imagen.resolve(), ejecutables)
        registro["casos"].append(resultado)
        a.salida.parent.mkdir(exist_ok=True, parents=True)
        a.salida.write_text(json.dumps(registro, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    errores = [e for c in registro["casos"] for e in c["errores"]]
    if errores:
        raise SystemExit("\n".join(errores))


if __name__ == "__main__":
    main()
