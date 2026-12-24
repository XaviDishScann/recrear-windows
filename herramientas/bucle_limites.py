"""Lote explícito de motores locales de confianza. No instala ni sustituye archivos.

El orden de las propuestas no determina la ganadora. Solo una candidata que
mejore en ajuste sin empatar puede pasar a la única evaluación del lote.
"""
from __future__ import annotations

import argparse
import json
import math
import os
import statistics
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

from ciclo_limites import CAIDA_GRAVE, CUENTAS, DATOS, MOTORES, decidir, exigir, huella


RONDA = Path(__file__).resolve().with_name("ciclo_limites.py")
GRUPOS = {"ajuste": {"DIS5K VD", "BSDS500 val"},
          "evaluacion": {"DIS5K TE4", "BSDS500 test"}}


def argumentos():
    p = argparse.ArgumentParser(description="Compara propuestas explícitas contra una base fija.")
    p.add_argument("--base", type=Path, default=MOTORES / "Recrear-Capas-dev7.exe")
    p.add_argument("--candidatos", type=Path, nargs="+", required=True,
                   help="Ejecutables locales de confianza, sin búsqueda automática")
    p.add_argument("--metodo", default="interiores")
    p.add_argument("--metodo-base", default="interiores")
    p.add_argument("--salida", type=Path, default=DATOS / "ciclo")
    p.add_argument("--trabajos", type=int, default=2)
    p.add_argument("--mismo-conjunto-que", type=Path, metavar="RESUMEN_JSON",
                   help="Control opcional de otra ronda completa de ajuste")
    p.add_argument("--evaluar", action="store_true",
                   help="Evaluar solo a la ganadora sin volver a ordenar propuestas")
    a = p.parse_args()
    if a.trabajos < 1:
        p.error("Se necesita al menos un trabajo.")
    a.salida = a.salida.resolve()
    return a


def motor(ruta, metodo):
    ruta = ruta.resolve(strict=True)
    return {"ruta": str(ruta), "metodo": metodo, "sha256": huella(ruta)}


def comprobar_motor(m):
    exigir(huella(Path(m["ruta"])) == m["sha256"], f"Cambió el ejecutable {m['ruta']}.")


def validar(datos, modo, base, candidato):
    exigir(datos["motores"] == {"base": base, "candidato": candidato},
           "Los motores medidos no coinciden con los solicitados.")
    grupos = datos["grupos"]
    exigir(datos["modo"] == modo and datos["conjunto"] == "ambos"
           and not datos["rapido"] and datos["limite"] is None
           and datos["tolerancia_px"] == 0 and datos["caida_grave_puntos"] == CAIDA_GRAVE
           and grupos.keys() == GRUPOS[modo], "La ronda no corresponde al protocolo completo.")
    cambios = {}
    for nombre, g in grupos.items():
        exigir((g["fotos"], g["referencias"]) == CUENTAS[nombre], f"Faltan casos en {nombre}.")
        d = g["candidato"]["f1_exacto_pct"] - g["base"]["f1_exacto_pct"]
        exigir(math.isfinite(d) and d == g["cambio_puntos"]
               and g["mejora_sin_caidas_graves"] == (d > 0 and not g["caidas_graves"])
               and (not g["particiones_identicas"] or d == 0),
               f"Medidas incoherentes en {nombre}.")
        cambios[nombre] = d
    apta = decidir(grupos, parcial=False)
    exigir(datos["recomendacion"] == ({"ajuste": "evaluar", "evaluacion": "revisar"}[modo]
                                     if apta else "conservar_base"), "Recomendación incoherente.")
    return {"apta": apta, "cambio_puntos": cambios,
            "ganancia_media": statistics.mean(cambios.values()),
            "sha256_conjunto": datos["sha256_conjunto"]}


def comparar(a, log, modo, base, candidato, control=None):
    for m in (base, candidato):
        comprobar_motor(m)
    cmd = [sys.executable, "-u", RONDA, "--base", base["ruta"], "--candidato", candidato["ruta"],
           "--metodo-base", base["metodo"], "--metodo", candidato["metodo"], "--modo", modo,
           "--salida", a.salida, "--trabajos", str(a.trabajos)]
    if control:
        cmd.extend(["--mismo-conjunto-que", control])
    carpeta = None
    with log.open("x", encoding="utf-8") as f, subprocess.Popen(
        cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, encoding="utf-8", errors="replace",
        env=dict(os.environ, PYTHONUTF8="1"),
    ) as proceso:
        for linea in proceso.stdout:
            f.write(linea)
            f.flush()
            print(linea, end="", flush=True)
            # La ronda anuncia antes de medir el directorio único que acaba de crear.
            if carpeta is None and linea.strip():
                carpeta = Path(linea.strip())
    exigir(proceso.returncode == 0 and carpeta is not None, f"Falló la ronda. Consulta {log}")
    exigir(carpeta.resolve().parent == a.salida and carpeta.name.startswith(modo + "-"),
           "Directorio de resultados inesperado.")
    resumen = carpeta / "resumen.json"
    datos = json.loads(resumen.read_text(encoding="utf-8"))
    resultado = validar(datos, modo, base, candidato)
    if control:
        exigir(datos["control_conjunto"], "Falta el control del conjunto.")
    resultado.update(resumen=str(resumen), log=str(log))
    return resultado


def elegir(propuestas):
    aptas = [p for p in propuestas if p.get("ajuste", {}).get("apta")]
    if not aptas:
        return None, "sin_mejora_admisible"
    aptas.sort(key=lambda p: p["ajuste"]["ganancia_media"], reverse=True)
    if len(aptas) > 1 and math.isclose(aptas[0]["ajuste"]["ganancia_media"],
                                       aptas[1]["ajuste"]["ganancia_media"],
                                       rel_tol=0, abs_tol=1e-12):
        return None, "empate"
    return aptas[0], "ajuste_superado"


def comparar_lote(a, destino, informe):
    base = informe["base"] = motor(a.base, a.metodo_base)
    vistos = {base["sha256"]: base["ruta"]}
    propuestas = informe["propuestas"]
    # Identificar todos los ejecutables antes de iniciar la primera comparación.
    for ruta in a.candidatos:
        m = motor(ruta, a.metodo)
        p = {"motor": m}
        propuestas.append(p)
        if m["sha256"] in vistos:
            p["duplicado_de"] = vistos[m["sha256"]]
        else:
            vistos[m["sha256"]] = m["ruta"]

    control = a.mismo_conjunto_que
    conjunto = None
    for i, p in enumerate(propuestas, 1):
        print(f"[{i}/{len(propuestas)}] {p['motor']['ruta']}", flush=True)
        if "duplicado_de" in p:
            print("Duplicado omitido.", flush=True)
            continue
        log = destino / f"ajuste-{i:03d}.log"
        r = p["ajuste"] = comparar(a, log, "ajuste", base, p["motor"], control)
        if conjunto is None:
            conjunto = r["sha256_conjunto"]
            control = Path(r["resumen"])
        exigir(r["sha256_conjunto"] == conjunto, "El conjunto cambió entre propuestas.")
        print(f"Ganancia media de {r['ganancia_media']:+.5f} puntos. "
              f"{'Apta' if r['apta'] else 'Descartada'}.", flush=True)

    comprobar_motor(base)
    for p in propuestas:
        comprobar_motor(p["motor"])
    ganadora, motivo = elegir(propuestas)
    informe["motivo"] = motivo
    if ganadora is None:
        return
    informe["ganadora_ajuste"] = ganadora["motor"]
    if not a.evaluar:
        informe["recomendacion"] = "evaluar"
        return

    print("Evaluación final de la única propuesta seleccionada.", flush=True)
    prueba = comparar(a, destino / "evaluacion.log", "evaluacion", base, ganadora["motor"])
    informe["evaluacion"] = prueba
    exigir(prueba["sha256_conjunto"] != conjunto, "Se reutilizó el conjunto de ajuste.")
    informe["motivo"] = "evaluacion_superada" if prueba["apta"] else "evaluacion_no_superada"
    if prueba["apta"]:
        informe["recomendacion"] = "revisar"


def main():
    a = argumentos()
    destino = a.salida / datetime.now(timezone.utc).strftime("lote-%Y%m%dT%H%M%S.%fZ")
    destino.mkdir(parents=True)
    print(f"Carpeta del lote  {destino}", flush=True)
    informe = {"recomendacion": "conservar_base", "propuestas": [], "evaluar": a.evaluar,
               "criterio": "Media de las ganancias de cada conjunto con el mismo peso."}
    try:
        comparar_lote(a, destino, informe)
    except (OSError, ValueError, RuntimeError, KeyError, TypeError, KeyboardInterrupt) as exc:
        informe.update(recomendacion="conservar_base", motivo="ronda_invalida",
                       error=str(exc) or type(exc).__name__)
        print(informe["error"], file=sys.stderr)
    (destino / "lote.json").write_text(
        json.dumps(informe, ensure_ascii=False, indent=2, allow_nan=False) + "\n", encoding="utf-8")
    print(informe["recomendacion"], informe["motivo"])
    if "error" in informe:
        return 1
    return 2 if informe["recomendacion"] == "conservar_base" else 0


if __name__ == "__main__":
    sys.exit(main())
