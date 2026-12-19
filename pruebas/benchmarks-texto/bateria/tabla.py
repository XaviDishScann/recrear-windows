# Tabla de la batería: python3 tabla.py PREFIJO  (lee PREFIJO_base.json, _af.json y _afx.json)
import json, sys
p = sys.argv[1]; vs = ["base", "af", "afx"]
R = {v: json.load(open(f"{p}_{v}.json"))["resumen"] for v in vs}
claves = ["1_identidad", "2_glifos_iou>=0.99", "2_hausdorff<=0.5", "3_interletraje", "4_linea_base<=0.25", "5_grosor±2%", "6_espaciado<=0.1px", "7_sustitucion_0px", "7_cambio_valido", "8_psnr>=40", "8_dE_p99<=2", "8_sin_restos", "texto_exacto"]
print(f"{'':22}" + "".join(f"{v + '-' + s:>8}" for v in vs for s in ("tr", "ho")))
for k in claves:
    fila = []
    for v in vs:
        for parte in ("entrenamiento", "reserva"):
            x = R[v][parte].get(k); x = x[0] if isinstance(x, list) else x
            fila.append(f"{x:8.1f}" if isinstance(x, (int, float)) else f"{'-':>8}")
    print(f"{k:22}" + "".join(fila))
print("casos", [R["base"][p]["casos"] for p in ("entrenamiento", "reserva")], "psnr med", [R[v][p]["psnr_mediana"] for v in vs for p in ("entrenamiento", "reserva")])
