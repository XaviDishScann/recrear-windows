"""Compara contra las etiquetas originales sin descartar fallos del clasificador."""
import argparse
import json
import math
from pathlib import Path
from statistics import mean, median

ESTILO = ("familia", "peso", "cursiva")
TOLERANCIAS = {"cuerpo": 0.25, "espaciado": 0.1, "espacios": 0.125}


def evaluar(registros):
    if not registros:
        raise ValueError("Muestra vacía")
    resumen = {"casos": len(registros), "medidas": 0, "empates": 0,
               "estilo_completo": 0, "estilo_y_geometria": 0, **dict.fromkeys(ESTILO, 0)}
    errores = {k: [] for k in TOLERANCIAS}
    totales = dict.fromkeys(errores, 0)
    for registro in registros:
        original = registro["original"]
        pred = registro["prediccion"] or {}
        univoco = bool(pred) and not pred["empate"]
        resumen["empates"] += int(pred.get("empate", False))
        completo = univoco
        for campo in ESTILO:
            acierto = univoco and pred.get(campo) == original[campo]
            resumen[campo] += int(acierto)
            completo &= acierto
        resumen["estilo_completo"] += int(completo)
        geometria = pred.get("geometria") or {}
        resumen["medidas"] += int(bool(geometria))
        if geometria:
            if not math.isclose(geometria["tracking"], geometria["espaciado"] * 1000 / geometria["cuerpo"],
                                abs_tol=1e-8):
                raise ValueError("Conversión de interletraje inválida")
        for campo, umbral in TOLERANCIAS.items():
            if campo == "espacios" and " " not in original["texto"]:
                continue
            totales[campo] += 1
            if not geometria:
                completo = False
                continue
            diferencia = abs(original[campo] - geometria[campo])
            if not math.isfinite(diferencia):
                raise ValueError("Diferencia no válida")
            errores[campo].append(diferencia)
            completo &= diferencia <= umbral
        resumen["estilo_y_geometria"] += int(completo)
    for campo, valores in errores.items():
        limite = TOLERANCIAS[campo]
        resumen[campo] = {"casos": totales[campo], "medidos": len(valores), "tolerancia_px": limite,
                          "dentro": sum(x <= limite for x in valores)}
        if valores:
            resumen[campo].update(mae=mean(valores), mediana=median(valores),
                                  p95=sorted(valores)[math.ceil(0.95 * len(valores)) - 1], maximo=max(valores))
    return resumen


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("entrada", type=Path, help="Carpeta con los cuatro informes o un informe local")
    args = p.parse_args()
    if args.entrada.is_file():
        datos = json.loads(args.entrada.read_text(encoding="utf8"))
        print(json.dumps(evaluar(datos["casos"]), ensure_ascii=False, indent=2, allow_nan=False))
        return
    resultado = {}
    for serie in ["ajuste", "reserva"]:
        datos = {}
        for variante in ["base", "medida"]:
            ruta = args.entrada / f"{variante}-{serie}.json"
            datos[variante] = json.loads(ruta.read_text(encoding="utf8"))
        if datos["base"]["catalogo"] != datos["medida"]["catalogo"]:
            raise ValueError("Distintos catálogos")
        if any(a["original"] != b["original"]
               for a, b in zip(datos["base"]["casos"], datos["medida"]["casos"], strict=True)):
            raise ValueError("Las parejas no corresponden")
        resultado[serie] = {}
        for variante, informe in datos.items():
            casos = informe["casos"]
            resultado[serie][variante] = {
                "todos": evaluar(casos),
                "dos_palabras": evaluar([c for c in casos if c["original"]["texto"].count(" ") == 1]),
                "rtl": evaluar([c for c in casos if c["original"]["escritura"] in ("hebreo", "arabe")]),
            }
    print(json.dumps(resultado, ensure_ascii=False, indent=2, allow_nan=False))


if __name__ == "__main__":
    main()
