# Prepara lo que la edición de texto necesita junto al .exe:
#   DESTINO/fuentes/<familia>/  metadata.json, LICENSE y files/*-latin-*.woff2 (y latin-ext), de cada paquete de
#                               codigo/texto/fuentes_app.txt (npm @fontsource: OFL, Apache o UFL, que permiten llevarlas)
#   DESTINO/tessdata/           eng.traineddata y spa.traineddata (tessdata_fast de Tesseract, Apache 2.0)
#   DESTINO/modelos/            el segundo lector: PP-OCRv5 latín de PaddleOCR en ONNX (Apache 2.0), con revisión fija y
#                               su SHA-256 comprobado (latin_rec.onnx, latin_dict.txt y el README del modelo); el detector
#                               de texto PP-OCRv5 mobile det (ONNX oficial de PaddlePaddle, Apache 2.0: det.onnx y su
#                               README) y el relleno de fondo MI-GAN (Picsart AI Research, MIT: migan.onnx y su LICENSE)
# Uso: python herramientas/preparar_texto.py DESTINO
# Los paquetes y los datos son solo datos: se descomprimen y se copian, no se ejecuta nada de ellos.
import hashlib, io, json, os, sys, tarfile, urllib.request

RAIZ = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TESS = "https://github.com/tesseract-ocr/tessdata_fast/raw/main/{}.traineddata"
# el segundo lector de texto (lector_nn.rs): una revisión fija del repositorio y la huella de cada archivo
MODELO = "https://huggingface.co/monkt/paddleocr-onnx/resolve/7b02d0a30a07ba2b92ad1ff5a8941ae2c633de65/{}"
MODELO_ARCHIVOS = [("languages/latin/rec.onnx", "latin_rec.onnx", "614ffc2d6d3902d360fad7f1b0dd455ee45e877069d14c4e51a99dc4ef144409"),
                   ("languages/latin/dict.txt", "latin_dict.txt", "3c0a8a79b612653c25f765271714f71281e4e955962c153e272b7b8c1d2b13ff"),
                   ("README.md", "README-PP-OCRv5.md", "783815b2d4127bbdf2847fac50d4dfa3b4ec58508324e43a7b41de66994f6611")]
# el detector de texto (detector_nn.rs) y el relleno de fondo (relleno_nn.rs): (url con revisión fija, nombre, SHA-256)
MODELOS_MAS = [
    ("https://huggingface.co/PaddlePaddle/PP-OCRv5_mobile_det_onnx/resolve/e6f4fa85f00e168c862bc462aebca69eef9b3d3d/inference.onnx", "det.onnx",
     "a431985659dc921974177a95adcfbb90fd9e51989a5e04d70d0b75f597b6e61d"),
    ("https://huggingface.co/PaddlePaddle/PP-OCRv5_mobile_det_onnx/resolve/e6f4fa85f00e168c862bc462aebca69eef9b3d3d/README.md", "README-PP-OCRv5-det.md",
     "951c155673ac6c15feb85857c9024a62266e5956d15319ce578a8f508f399d66"),
    ("https://huggingface.co/andraniksargsyan/migan/resolve/406830d0fa60666da0071c342ad2fbc8f30c5c64/migan.onnx", "migan.onnx",
     "593eba0b7e04730f1b61c0a3cbca68d97d8d6a7ff5c6a44a7b9d7fcd880fc5ae"),
    ("https://huggingface.co/andraniksargsyan/migan/resolve/406830d0fa60666da0071c342ad2fbc8f30c5c64/LICENSE", "LICENSE-MI-GAN.txt",
     "13348eaaebc0b07b0faf3a92db04e0858737713a917d064b599c87cac05b571f"),
]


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
    dm = os.path.join(destino, "modelos"); os.makedirs(dm, exist_ok=True)
    for ruta, nombre, huella in MODELO_ARCHIVOS:
        b = bajar(MODELO.format(ruta))
        if hashlib.sha256(b).hexdigest() != huella:
            raise RuntimeError(f"{ruta}: la huella SHA-256 no coincide (archivo cambiado o dañado)")
        open(os.path.join(dm, nombre), "wb").write(b)
    for url, nombre, huella in MODELOS_MAS:
        b = bajar(url)
        if hashlib.sha256(b).hexdigest() != huella:
            raise RuntimeError(f"{nombre}: la huella SHA-256 no coincide (archivo cambiado o dañado)")
        open(os.path.join(dm, nombre), "wb").write(b)
    print(f"{len(lista)} familias ({total} archivos .woff2) en {df}; eng y spa en {dt}; segundo lector, detector y relleno en {dm}")


if __name__ == "__main__":
    main()
