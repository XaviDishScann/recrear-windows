"""Recalcula los recuentos desde los casos. Falla ante campos incompletos o umbrales cambiados."""
from collections import defaultdict
import json
import math
from pathlib import Path
import sys


def exigir(condicion, motivo):
    if not condicion:
        raise ValueError(motivo)


def verificar(datos):
    exigir(datos["protocolo"] == 1 and datos["umbral_rel"] == 0.04, "Protocolo no reconocido")
    exigir(datos["casos"] and datos["familias"] > 0, "Sin muestra")
    grupos = defaultdict(list)
    for i, c in enumerate(datos["casos"]):
        exigir(c["i"] == i, "Caso omitido o duplicado")
        for campo in ("disponible", "estilo_exacto", "sugiere_sin", "acepta_con", "acepta_sin"):
            exigir(type(c[campo]) is bool, f"Indicador no booleano en {i}")
        for pista in ("con", "sin"):
            error = c["error_" + pista]
            exigir(error is None or (math.isfinite(error) and error >= 0), f"Error inválido en {i}")
            exigir(c["acepta_" + pista] == (error is not None and error <= datos["umbral_rel"]),
                   f"Umbral incoherente en {i}")
        r = c["rango_familia"]
        exigir(r is None or (type(r) is int and 1 <= r <= 5 and c["disponible"]), f"Rango ilegal en {i}")
        exigir(not c["estilo_exacto"] or r == 1, f"Estilo exacto sin familia exacta en {i}")
        exigir(not c["acepta_con"] or c["disponible"], f"Positivo sin caso disponible en {i}")
        exigir(not c["acepta_sin"] or c["sugiere_sin"], f"Falso positivo sin respuesta en {i}")
        exigir(not c["sugiere_sin"] or c["alternativas"] > 0, f"Sugerencia sin alternativas en {i}")
        for g in ("total", "escritura/" + c["escritura"], "estilo/" + c["estilo"]):
            grupos[g].append(c)
    exigir(set(datos["grupos"]) == set(grupos), "Faltan grupos o hay grupos ajenos")
    for k, casos in grupos.items():
        pos = [c for c in casos if c["disponible"]]
        esperado = {
            "con_fuente": {
                "n": len(pos),
                "familia_top1": sum(c["rango_familia"] == 1 for c in pos),
                "familia_top5": sum(c["rango_familia"] is not None for c in pos),
                "familia_peso_cursiva_top1": sum(c["estilo_exacto"] for c in pos),
                "aceptadas": sum(c["acepta_con"] for c in pos),
                "aceptadas_correctas": sum(c["acepta_con"] and c["rango_familia"] == 1 for c in pos),
            },
            "sin_fuente": {
                "n": len(casos),
                "n_con_alternativas": sum(c["alternativas"] > 0 for c in casos),
                "sugerencias": sum(c["sugiere_sin"] for c in casos),
                "falsos_positivos": sum(c["acepta_sin"] for c in casos),
                "rechazos": sum(not c["acepta_sin"] for c in casos),
            }
        }
        exigir(datos["grupos"][k] == esperado, f"Recuentos inconsistentes en {k}")
    return datos["grupos"]["total"]


if __name__ == "__main__":
    if not sys.argv[1:]:
        raise SystemExit("Uso: verificar.py INFORME.json [OTRO.json ...]")
    for informe in sys.argv[1:]:
        print(verificar(json.loads(Path(informe).read_text(encoding="utf8"))))
