# Prepara lo que la edición de texto necesita junto al .exe:
#   DESTINO/fuentes/<familia>/  metadata.json, LICENSE y files/*-latin-*.woff2 (y latin-ext), de cada paquete de
#                               codigo/texto/fuentes_app.txt (npm @fontsource: OFL, Apache o UFL, que permiten llevarlas)
#   DESTINO/tessdata/           eng.traineddata y spa.traineddata (tessdata_fast de Tesseract, Apache 2.0)
# Uso: python prueba/preparar_texto.py DESTINO
# Los paquetes y los datos son solo datos: se descomprimen y se copian, no se ejecuta nada de ellos.
import io, json, os, sys, tarfile, urllib.request

RAIZ = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TESS = "https://github.com/tesseract-ocr/tessdata_fast/raw/main/{}.traineddata"


def bajar(url, intentos=4):
    for k in range(intentos):
        try:
            with urllib.request.urlopen(url, timeout=120) as r:
                return r.read()
        except Exception as e:
            if k == intentos - 1:
                raise RuntimeError(f"no pude bajar {url}: {e}")


def fuente(paquete, destino):
    nombre, version = paquete.rsplit("@", 1)
    corto = nombre.split("/")[1]
    tgz = bajar(f"https://registry.npmjs.org/{nombre}/-/{corto}-{version}.tgz")
    sal = os.path.join(destino, corto)
    os.makedirs(os.path.join(sal, "files"), exist_ok=True)
    n = 0
    with tarfile.open(fileobj=io.BytesIO(tgz), mode="r:gz") as t:
        for m in t.getmembers():
            if not m.isfile():
                continue
            ruta = m.name.split("/", 1)[1] if "/" in m.name else m.name
            base = os.path.basename(ruta)
            if ruta in ("metadata.json", "LICENSE", "LICENSE.md", "OFL.txt"):
                fuera = os.path.join(sal, base)
            elif ruta.startswith("files/") and base.endswith(("-normal.woff2", "-italic.woff2")) and ("-latin-" in base):
                fuera = os.path.join(sal, "files", base)
                n += 1
            else:
                continue
            with open(fuera, "wb") as f:
                f.write(t.extractfile(m).read())
    if n == 0 or not os.path.exists(os.path.join(sal, "metadata.json")):
        raise RuntimeError(f"{paquete}: sin archivos latin o sin metadata.json")
    lic = json.load(open(os.path.join(sal, "metadata.json"), encoding="utf-8"))["license"]["type"]
    if lic not in ("OFL-1.1", "Apache-2.0", "UFL-1.0"):
        raise RuntimeError(f"{paquete}: licencia {lic} no prevista")
    return n


def main():
    destino = sys.argv[1]
    lista = [l.strip() for l in open(os.path.join(RAIZ, "codigo", "texto", "fuentes_app.txt"), encoding="utf-8") if l.strip() and not l.startswith("#")]
    df = os.path.join(destino, "fuentes"); os.makedirs(df, exist_ok=True)
    total = 0
    for p in lista:
        total += fuente(p, df)
    dt = os.path.join(destino, "tessdata"); os.makedirs(dt, exist_ok=True)
    for idioma in ("eng", "spa"):
        b = bajar(TESS.format(idioma))
        if len(b) < 1_000_000:
            raise RuntimeError(f"{idioma}.traineddata demasiado pequeño ({len(b)} bytes)")
        open(os.path.join(dt, f"{idioma}.traineddata"), "wb").write(b)
    print(f"{len(lista)} familias ({total} archivos .woff2) en {df}; eng y spa en {dt}")


if __name__ == "__main__":
    main()
