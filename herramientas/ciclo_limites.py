"""Compara dos motores locales sin entrenar, cambiar ni publicar ejecutables.

Requiere Python 3.10+, NumPy, Pillow y SciPy. Cada invocación constituye una
ronda. Para un nuevo candidato se repite el ajuste, nunca se usa evaluación
para elegir parámetros. La caché identifica contenido, método y partición.
"""
from __future__ import annotations

import argparse
import csv
import hashlib
import json
import math
import os
import statistics
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.io import loadmat


SALIDA = Path(__file__).resolve().parents[1] / "salida"
DATOS = SALIDA / "validar-limites"
MOTORES = SALIDA / "Recrear-local"
MEDIDAS = ("f1_exacto_pct", "precision_pct", "exhaustividad_pct")
CAIDA_GRAVE = 5.0  # Puntos de F1 por imagen, sin alterar el umbral del 98 %.
CUENTAS = {  # Fotos y anotaciones de las particiones locales completas.
    "DIS5K VD": (10, 10), "DIS5K TE4": (22, 22),
    "BSDS500 val": (100, 546), "BSDS500 test": (200, 1063),
}


def exigir(condicion, mensaje):
    if not condicion:
        raise ValueError(mensaje)


def argumentos():
    p = argparse.ArgumentParser(description="Compara límites exactos a cero píxeles de tolerancia.")
    p.add_argument("--base", type=Path, default=MOTORES / "Recrear-Capas-dev7.exe")
    p.add_argument("--candidato", type=Path, default=MOTORES / "Recrear-Capas-dev8.exe")
    p.add_argument("--metodo", default="interiores", help="Método del candidato")
    p.add_argument("--metodo-base", default="interiores")
    p.add_argument("--modo", choices=["ajuste", "evaluacion"], default="ajuste",
                   help="VD y val para ajuste. TE4 y test solo para evaluación explícita.")
    p.add_argument("--conjunto", choices=["dis", "bsds", "ambos"], default="ambos")
    p.add_argument("--rapido", action="store_true",
                   help="Primera referencia por foto. Solo para diagnóstico en ajuste.")
    p.add_argument("--limite", type=int, help="Primeras N fotos de cada conjunto de ajuste.")
    p.add_argument("--trabajos", type=int, default=2, help="Procesos en paralelo")
    p.add_argument("--salida", type=Path, default=DATOS / "ciclo")
    p.add_argument("--sin-cache", action="store_true", help="Fuerza ejecuciones independientes")
    p.add_argument("--mismo-conjunto-que", type=Path, metavar="RESUMEN_JSON",
                   help="Exige las mismas fotos y anotaciones que una ronda completa del mismo modo.")
    p.add_argument("--exigir-mejora", action="store_true", help="Devuelve 2 si no se recomienda avanzar")
    a = p.parse_args()
    if a.trabajos < 1 or (a.limite is not None and a.limite < 1):
        p.error("El número de trabajos y el límite deben ser positivos.")
    if a.modo == "evaluacion" and (a.rapido or a.limite is not None):
        p.error("La evaluación requiere todas las fotos y referencias del conjunto indicado.")
    if a.mismo_conjunto_que and (a.rapido or a.limite is not None):
        p.error("El control de identidad requiere todas las fotos y referencias.")
    return a


def huella(archivo):
    digest = hashlib.sha256()
    with archivo.open("rb") as f:
        for bloque in iter(lambda: f.read(1024 * 1024), b""):
            digest.update(bloque)
    return digest.hexdigest()


@dataclass(frozen=True)
class Caso:
    grupo: str
    foto: Path
    referencia: Path
    capas: int


def casos(a):
    evaluacion = a.modo == "evaluacion"
    if a.conjunto != "bsds":
        banco = DATOS / "banco-alta"
        grupo = "TE4" if evaluacion else "VD"
        fotos = sorted((banco / "images").glob(grupo + "_*.jpg"))
        exigir(len(fotos) == CUENTAS["DIS5K " + grupo][0], f"Partición incorrecta en {banco}.")
        for foto in fotos[:a.limite]:
            yield Caso("DIS5K " + grupo, foto, banco / "masks" / (foto.stem + ".png"), 2)
    if a.conjunto != "dis":
        grupo = "test" if evaluacion else "val"
        banco = DATOS / "berkeley" / grupo
        fotos = sorted(banco.glob("*.jpg"))
        exigir(len(fotos) == CUENTAS["BSDS500 " + grupo][0], f"Partición incorrecta en {banco}.")
        for foto in fotos[:a.limite]:
            yield Caso("BSDS500 " + grupo, foto, foto.with_suffix(".mat"), 8)


def etiquetas(caso, rapido):
    """Conserva las etiquetas originales de cada anotador en la cuadrícula nativa."""
    if caso.referencia.suffix == ".png":
        with Image.open(caso.referencia) as im:
            exigir(im.mode == "L", "La máscara DIS5K debe ser monocroma de 8 bits.")
            return [np.array(im)]
    contenido = loadmat(caso.referencia, variable_names=["groundTruth"],
                        struct_as_record=False, squeeze_me=True)
    refs = np.ravel(contenido["groundTruth"])
    exigir(len(refs) > 1, "Faltan anotadores de BSDS500.")
    resultado = []
    for ref in (refs[:1] if rapido else refs):
        m = np.asarray(ref.Segmentation)
        exigir(m.ndim == 2 and m.dtype.kind in "ui" and m.min() >= 0 and m.max() <= 65535,
               "El mapa de regiones no cabe en 16 bits.")
        resultado.append(np.ascontiguousarray(m, dtype=np.uint16))
    return resultado


def referencia(m):
    bordes = sum(np.count_nonzero(np.diff(m, axis=e)) for e in (0, 1))
    exigir(bordes > 0, "Referencia sin bordes evaluables.")
    # El lector PNG de Recrear recibe enteros de 16 bits en orden de red.
    datos = m.astype(m.dtype.newbyteorder(">"), copy=False)
    return int(bordes), hashlib.sha256(datos.tobytes()).hexdigest()


def comprobar(r, tam, capas, esperado):
    for k in ("sha256_rgba", "sha256_capas"):
        exigir(len(r[k]) == 64 and len(bytes.fromhex(r[k])) == 32, f"Huella incorrecta de {k}.")
    exigir((r["ancho"], r["alto"]) == tam and 1 <= r["capas"] <= capas,
           "Dimensiones o número de capas inesperados.")
    exigir(r["distintos"] == r["sin_cubrir"] == r["solapados"] == r["tolerancia_px"] == 0,
           "Falló la recomposición, la cobertura o la tolerancia exacta.")
    exigir((r["bordes_ref"], r["sha256_etiquetas_referencia"]) == esperado,
           "La referencia leída por el motor no coincide con la original.")
    tp, fp, fn = r["tp"], r["fp"], r["fn"]
    exigir(all(type(x) is int and x >= 0 for x in (tp, fp, fn)), "Conteo inválido.")
    exigir(tp + fp == r["bordes_pred"] and tp + fn == r["bordes_ref"], "Conteo incoherente.")
    total = 2 * tp + fp + fn
    exigir(r["evaluable"] and r["cumple_98"] == (200 * tp >= 98 * total), "Umbral incoherente.")
    calculos = (200 * tp / total, 100 * tp / (tp + fp) if tp + fp else None, 100 * tp / (tp + fn))
    for k, x in zip(MEDIDAS, calculos):
        exigir(r[k] is None if x is None else math.isclose(r[k], x, rel_tol=0, abs_tol=1e-9),
               f"Medición incoherente de {k}.")


def ejecutar(motor, caso, foto_sha, m, esperado, cache):
    clave = [1, motor["sha256"], motor["metodo"], caso.capas, foto_sha, *esperado]
    llave = hashlib.sha256(json.dumps(clave).encode()).hexdigest()
    ruta = cache / (llave + ".json") if cache else None
    if ruta and ruta.exists():
        r = json.loads(ruta.read_text(encoding="utf-8"))
        comprobar(r, m.shape[::-1], caso.capas, esperado)
        return r, True
    with tempfile.TemporaryDirectory(prefix="recrear-") as tmp:
        referencia_png, salida = Path(tmp) / "referencia.png", Path(tmp) / "medicion.json"
        # Solo se serializan los mapas de etiquetas existentes. No hay recorte ni interpolación.
        if caso.referencia.suffix == ".png":
            referencia_png = caso.referencia
        else:
            Image.fromarray(m).save(referencia_png)
        args = [motor["ruta"], "--comparar-limites", caso.foto, referencia_png,
                salida, str(caso.capas), motor["metodo"], "1"]
        proceso = subprocess.run(args, env=dict(os.environ, RAYON_NUM_THREADS="2"),
                                 creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
                                 capture_output=True, timeout=180)
        if proceso.returncode:
            raise RuntimeError(proceso.stderr.decode(errors="replace")[-600:] or
                               f"El motor terminó con código {proceso.returncode}.")
        r = json.loads(salida.read_text(encoding="utf-8"))
    comprobar(r, m.shape[::-1], caso.capas, esperado)
    if ruta:
        # Publicar entradas completas incluso con dos rondas concurrentes.
        with tempfile.NamedTemporaryFile(dir=cache, delete=False, mode="w", encoding="utf-8") as f:
            json.dump(r, f, allow_nan=False)
        Path(f.name).replace(ruta)
    return r, False


def evaluar(caso, motores, a, cache):
    foto_sha = huella(caso.foto)
    mapas = etiquetas(caso, a.rapido)
    with Image.open(caso.foto) as im:
        exigir(all(m.shape[::-1] == im.size for m in mapas), "Tamaño de referencia incorrecto.")
    fila = {"grupo": caso.grupo, "foto": caso.foto.stem, "max_capas": caso.capas,
            "referencias": len(mapas), "tolerancia_px": 0, "sha256_foto": foto_sha}
    esperados = [referencia(m) for m in mapas]
    fila["sha256_referencia"] = huella(caso.referencia)
    aciertos_cache = 0
    rgba = set()
    particiones = []
    for nombre, motor in motores.items():
        resultados = []
        for m, esperado in zip(mapas, esperados):
            r, desde_cache = ejecutar(motor, caso, foto_sha, m, esperado, cache)
            aciertos_cache += int(desde_cache)
            resultados.append(r)
            rgba.add(r["sha256_rgba"])
        huellas = {r["sha256_capas"] for r in resultados}
        exigir(len(huellas) == 1, f"{nombre} cambió su partición según la referencia.")
        fila[nombre + "_sha256_capas"] = huellas.pop()
        particiones.append((fila[nombre + "_sha256_capas"],
                            [(r["tp"], r["fp"], r["fn"]) for r in resultados]))
        fila[nombre + "_metodo_observado"] = resultados[0]["metodo"]
        for k in MEDIDAS:
            # La precisión de una partición que no detecta ningún borde se puntúa con cero.
            fila[nombre + "_" + k] = statistics.mean(r[k] or 0.0 for r in resultados)
        fila[nombre + "_peor_anotador_pct"] = min(r["f1_exacto_pct"] for r in resultados)
        fila[nombre + "_todas_98"] = all(r["cumple_98"] for r in resultados)
    exigir(len(rgba) == 1, "La decodificación de la fotografía cambió.")
    fila["particion_identica"] = particiones[0] == particiones[1]
    fila["cambio_puntos"] = fila["candidato_f1_exacto_pct"] - fila["base_f1_exacto_pct"]
    fila["caida_grave"] = fila["cambio_puntos"] <= -CAIDA_GRAVE
    return fila, aciertos_cache


def medidas(filas, nombre):
    f1 = [r[nombre + "_f1_exacto_pct"] for r in filas]
    return {
        **{k: statistics.mean(r[nombre + "_" + k] for r in filas) for k in MEDIDAS},
        "mediana_f1_pct": statistics.median(f1),
        "peor_f1_pct": min(f1),
        "fotos_98_todas_referencias": sum(r[nombre + "_todas_98"] for r in filas),
    }


def resumen(filas):
    base, nuevo = medidas(filas, "base"), medidas(filas, "candidato")
    cambio = nuevo["f1_exacto_pct"] - base["f1_exacto_pct"]
    graves = [r["foto"] for r in filas if r["caida_grave"]]
    return {
        "fotos": len(filas),
        "referencias": sum(r["referencias"] for r in filas),
        "base": base,
        "candidato": nuevo,
        "cambio_puntos": cambio,
        "mejoran": sum(r["cambio_puntos"] > 0 for r in filas),
        "retroceden": sum(r["cambio_puntos"] < 0 for r in filas),
        "caidas_graves": graves,
        "particiones_identicas": all(r["particion_identica"] for r in filas),
        "mejora_sin_caidas_graves": cambio > 0 and not graves,
    }


def decidir(grupos, parcial):
    # Se acepta conservar una rama intacta al mejorar la otra. Un empate
    # de medias con particiones diferentes no equivale a dejarla intacta.
    if parcial:
        return False
    estados = list(grupos.values())
    return (any(g["mejora_sin_caidas_graves"] for g in estados)
            and all(g["mejora_sin_caidas_graves"] or g["particiones_identicas"] for g in estados))


def identificar(a, tareas):
    # El contenido de cada .mat identifica todas las referencias que contiene.
    lista = sorted((t.grupo, t.foto.stem, t.capas, huella(t.foto), huella(t.referencia))
                   for t in tareas)
    identidad = hashlib.sha256(json.dumps(lista).encode()).hexdigest()
    if a.mismo_conjunto_que:
        anterior = json.loads(a.mismo_conjunto_que.read_text(encoding="utf-8"))
        exigir(anterior.get("modo") == a.modo and anterior.get("conjunto") == a.conjunto
               and not anterior.get("rapido") and anterior.get("limite") is None
               and anterior.get("sha256_conjunto") == identidad,
               "Cambió el conjunto o la ronda de control es incompatible. Se conserva la base.")
    return identidad


def comprobar_conjunto(a, filas, grupos, identidad):
    campos = ("grupo", "foto", "max_capas", "sha256_foto", "sha256_referencia")
    lista = sorted(tuple(r[k] for k in campos) for r in filas)
    exigir(hashlib.sha256(json.dumps(lista).encode()).hexdigest() == identidad,
           "Los datos cambiaron durante la comparación.")
    if not a.rapido and a.limite is None:
        for nombre, g in grupos.items():
            exigir((g["fotos"], g["referencias"]) == CUENTAS[nombre],
                   f"Partición incompleta de {nombre}. Revisar cantidad de fotos y anotaciones.")


def main():
    a = argumentos()
    motores = {}
    for nombre, ruta, metodo in (("base", a.base, a.metodo_base),
                                 ("candidato", a.candidato, a.metodo)):
        motores[nombre] = {"ruta": str(ruta.resolve()), "sha256": huella(ruta), "metodo": metodo}
    tareas = list(casos(a))
    identidad = identificar(a, tareas)
    inicio = datetime.now(timezone.utc)
    destino = a.salida / (a.modo + inicio.strftime("-%Y%m%dT%H%M%S.%fZ"))
    destino.mkdir(parents=True)
    cache = None if a.sin_cache else a.salida / "cache"
    if cache:
        cache.mkdir(exist_ok=True)
    print(destino.resolve(), flush=True)
    filas = []
    aciertos = 0

    def comparar(caso):
        try:
            return evaluar(caso, motores, a, cache)
        except Exception as e:
            raise RuntimeError(f"{caso.grupo} {caso.foto.stem} — {e}") from e

    pool = ThreadPoolExecutor(max_workers=a.trabajos)
    try:
        for i, (fila, n) in enumerate(pool.map(comparar, tareas), 1):
            filas.append(fila)
            aciertos += n
            if i % 10 == 0 or i == len(tareas):
                print(f"{i}/{len(tareas)} fotos verificadas", flush=True)
    finally:
        pool.shutdown(cancel_futures=True)

    for motor in motores.values():
        exigir(huella(Path(motor["ruta"])) == motor["sha256"], "Cambió un ejecutable durante la ronda.")
    grupos = {g: resumen([r for r in filas if r["grupo"] == g])
              for g in sorted({r["grupo"] for r in filas})}
    parcial = a.rapido or a.limite is not None or a.conjunto != "ambos"
    comprobar_conjunto(a, filas, grupos, identidad)
    avanzar = decidir(grupos, parcial)
    recomendacion = "evaluar" if a.modo == "ajuste" else "revisar"
    if not avanzar:
        recomendacion = "diagnostico_parcial" if parcial else "conservar_base"
    informe = {
        "inicio_utc": inicio.isoformat(), "modo": a.modo, "motores": motores,
        "conjunto": a.conjunto, "rapido": a.rapido, "limite": a.limite,
        "tolerancia_px": 0, "aciertos_cache": aciertos, "caida_grave_puntos": CAIDA_GRAVE,
        "sha256_conjunto": identidad, "control_conjunto": bool(a.mismo_conjunto_que),
        "criterio": "Mejorar al menos un conjunto completo, mejorar o mantener idénticas "
                    "las particiones del otro y evitar caídas graves por foto.",
        "promedio": "Por anotador dentro de cada foto y luego por foto dentro de cada conjunto.",
        "recomendacion": recomendacion, "grupos": grupos,
    }
    for nombre, registros in (("fotos.csv", filas), ("retrocesos.csv", sorted(
            (r for r in filas if r["cambio_puntos"] < 0), key=lambda r: r["cambio_puntos"]))):
        with (destino / nombre).open("w", encoding="utf-8-sig", newline="") as f:
            tabla = csv.DictWriter(f, fieldnames=list(filas[0]))
            tabla.writeheader()
            tabla.writerows(registros)
    (destino / "resumen.json").write_text(
        json.dumps(informe, ensure_ascii=False, indent=2, allow_nan=False) + "\n", encoding="utf-8")
    for grupo, datos in grupos.items():
        print(f"{grupo}  {datos['base']['f1_exacto_pct']:.4f} % -> "
              f"{datos['candidato']['f1_exacto_pct']:.4f} %  "
              f"({datos['mejoran']} mejoran, {datos['retroceden']} retroceden)")
    print(recomendacion)
    return 2 if a.exigir_mejora and not avanzar else 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, RuntimeError) as exc:
        sys.exit(f"Ronda inválida — {exc}")
