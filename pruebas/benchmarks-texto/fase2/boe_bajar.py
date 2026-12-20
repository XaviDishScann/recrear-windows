"""BOE-ES (fase 2): baja disposiciones del BOE para la prueba de documentos administrativos en español.
Uso: python3 -I boe_bajar.py SALIDA DESDE HASTA [--por-dia N]      (fechas AAAAMMDD; días laborables)
De cada sumario (API de datos abiertos: https://www.boe.es/datosabiertos/api/boe/sumario/AAAAMMDD) toma N disposiciones
de las secciones I (Disposiciones generales) y III (Otras disposiciones), las de CRC32 del identificador más bajo
(siempre las mismas). No toma la sección II (nombramientos: nombres de personas) ni los anuncios. Guarda los PDF en
SALIDA/pdf/ y la lista en SALIDA/documentos.json (identificador, fecha, sección, departamento, título, url).
Fuente de los datos: Agencia Estatal Boletín Oficial del Estado (reutilización permitida con cita:
https://www.boe.es/informacion/aviso_legal/index.php). Los PDF no se suben al repositorio."""
import datetime, json, os, sys, time, urllib.request, zlib

args = [a for a in sys.argv[1:] if not a.startswith("--")]
n_dia = int(sys.argv[sys.argv.index("--por-dia") + 1]) if "--por-dia" in sys.argv else 1
if "--por-dia" in sys.argv: args.remove(str(n_dia))
SAL, DESDE, HASTA = args[:3]
os.makedirs(os.path.join(SAL, "pdf"), exist_ok=True)

def bajar(url, json_=False, intentos=4):
    for k in range(intentos):
        try:
            req = urllib.request.Request(url, headers={"Accept": "application/json"} if json_ else {})
            with urllib.request.urlopen(req, timeout=60) as r: return r.read()
        except Exception as e:
            if k == intentos - 1: raise
            time.sleep(2 * (k + 1))

def lista(v): return v if isinstance(v, list) else ([v] if v else [])

docs = []
d = datetime.date(int(DESDE[:4]), int(DESDE[4:6]), int(DESDE[6:]))
fin = datetime.date(int(HASTA[:4]), int(HASTA[4:6]), int(HASTA[6:]))
while d <= fin:
    if d.weekday() < 6:  # el BOE sale de lunes a sábado
        f = d.strftime("%Y%m%d")
        try: s = json.loads(bajar(f"https://www.boe.es/datosabiertos/api/boe/sumario/{f}", json_=True))
        except Exception as e: print(f, "sin sumario:", e); d += datetime.timedelta(days=1); continue
        items = []
        for dia in lista(s.get("data", {}).get("sumario", {}).get("diario")):
            for sec in lista(dia.get("seccion")):
                if sec.get("codigo") not in ("1", "3"): continue
                for dep in lista(sec.get("departamento")):
                    for ep in lista(dep.get("epigrafe")) + [dep]:
                        for it in lista(ep.get("item")):
                            url = (it.get("url_pdf") or {}).get("texto")
                            if url: items.append({"id": it["identificador"], "fecha": f, "seccion": sec["codigo"], "departamento": dep.get("nombre"), "titulo": it.get("titulo"), "url": url})
        vistos = set(); unicos = [x for x in items if not (x["id"] in vistos or vistos.add(x["id"]))]
        for x in sorted(unicos, key=lambda x: zlib.crc32(x["id"].encode()))[:n_dia]:
            ruta = os.path.join(SAL, "pdf", x["id"] + ".pdf")
            if not os.path.exists(ruta): open(ruta, "wb").write(bajar(x["url"])); time.sleep(0.3)
            docs.append(x)
        print(f, len(unicos), "disposiciones en I y III;", "tomadas", min(n_dia, len(unicos)), flush=True)
        time.sleep(0.3)
    d += datetime.timedelta(days=1)
json.dump(docs, open(os.path.join(SAL, "documentos.json"), "w"), ensure_ascii=False, indent=0)
print(len(docs), "documentos")
