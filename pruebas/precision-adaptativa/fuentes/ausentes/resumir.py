"""Cuenta propuestas erróneas comparando cada recorte con y sin su familia."""
import argparse
import json
import math
from pathlib import Path


def evaluar(con_familia, sin_familia):
    catalogo = sin_familia["catalogo"]
    assert len(catalogo) == con_familia["catalogo"] == len(set(catalogo))
    assert sin_familia["columnas"] == ["familia", "peso", "cursiva", "error", "medida"]
    cortes = [0.01, 0.05, 0.12, 0.24]
    conocidos, primeras, finalistas = [], [], []
    usados, empates, cerca, medidas_cinco = set(), 0, 0, 0
    grupos = {}
    for p, n in zip(con_familia["casos"], sin_familia["casos"], strict=True):
        o, r = p["original"], p["prediccion"]
        assert n["archivo"] == o["archivo"] and n["archivo"] not in usados
        usados.add(n["archivo"])
        assert n["retirada"] == o["familia"] and catalogo.count(n["retirada"]) == 1
        assert not r["empate"] and all(o[k] == r[k] for k in ("familia", "peso", "cursiva"))
        conocidos.append(r["error"])
        filas = n["finalistas"]
        assert bool(filas) == (n["aviso"] is None)
        assert all(f[0] in catalogo and f[0] != n["retirada"] and
                   math.isfinite(f[3]) and 0 <= f[3] < 1 and isinstance(f[4], bool) for f in filas)
        assert all(a[3] <= b[3] for a, b in zip(filas, filas[1:]))
        g = grupos.setdefault(o["escritura"], {"casos": 0, "propuesta": 0, "primera_con_medida": 0})
        g["casos"] += 1
        if not filas:
            continue
        nombre, peso, it, error, medida = filas[0]
        g["propuesta"] += 1
        g["primera_con_medida"] += medida
        primeras.append(dict(archivo=o["archivo"], retirada=n["retirada"], sugerida=nombre,
                             peso=peso, cursiva=it, error=error, medida=medida))
        finalistas.extend(filas)
        medidas_cinco += any(f[4] for f in filas[:5])
        if len(filas) > 1:
            margen = filas[1][3] - error
            empates += margen < 1e-5
            cerca += margen <= 0.01
    assert usados
    return {
        "casos": len(usados),
        "familias_disponibles_por_consulta": len(catalogo) - 1,
        "con_propuesta": len(primeras),
        "sin_propuesta": len(usados) - len(primeras),
        "empates": empates,
        "margen_hasta_0_01": cerca,
        "primera_con_medida": sum(f["medida"] for f in primeras),
        "alguna_medida_entre_cinco_primeras": medidas_cinco,
        "total_finalistas": len(finalistas),
        "finalistas_con_medida": sum(f[4] for f in finalistas),
        "maximo_error_con_familia": max(conocidos),
        "cortes": [
            {"error_maximo": t, "lineas_correctas_con_familia": sum(x <= t for x in conocidos),
             "lineas_ajenas_sin_familia": sum(f["error"] <= t for f in primeras),
             "finalistas_ajenas_sin_familia": sum(f[3] <= t for f in finalistas)}
            for t in cortes
        ],
        "escrituras": grupos,
        "tres_mas_parecidas": sorted(primeras, key=lambda x: x["error"])[:3],
    }


if __name__ == "__main__":
    carpeta = Path(__file__).resolve().parent
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("informe", type=Path, nargs="?", default=carpeta / "reserva.json")
    parser.add_argument("--referencia", type=Path, default=carpeta.parent / "medida-reserva.json")
    args = parser.parse_args()
    positivo = json.loads(args.referencia.read_text(encoding="utf8"))
    negativo = json.loads(args.informe.read_text(encoding="utf8"))
    print(json.dumps(evaluar(positivo, negativo), ensure_ascii=False, allow_nan=False, indent=2))
