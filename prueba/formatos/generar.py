"""Genera los archivos de prueba de los formatos que abre la app de escritorio además de PNG/JPG/TIFF/PSD.
Todos salen de prueba/imagenes/openmoji_castillo.png (OpenMoji, CC BY-SA 4.0) o están escritos aquí a mano.
Uso: python prueba/formatos/generar.py   (necesita Pillow y, para el JPEG XL, ffmpeg con libjxl; los archivos ya generados
están en el repositorio)"""
import os, struct, subprocess, zlib
from PIL import Image

AQUI = os.path.dirname(os.path.abspath(__file__))
src = Image.open(os.path.join(AQUI, "..", "imagenes", "openmoji_castillo.png")).convert("RGBA")

src.save(os.path.join(AQUI, "castillo.webp"), lossless=True)
src.save(os.path.join(AQUI, "castillo_q80.webp"), quality=80, method=6)
src.convert("RGB").resize((240, 240), Image.LANCZOS).save(os.path.join(AQUI, "castillo.bmp"))  # pequeña: el BMP no comprime
src.save(os.path.join(AQUI, "castillo.gif"))  # paleta con transparencia
src.save(os.path.join(AQUI, "castillo.ico"), sizes=[(16, 16), (48, 48), (256, 256)])
src.convert("RGB").resize((240, 240), Image.LANCZOS).save(os.path.join(AQUI, "castillo.tif"), compression="tiff_lzw")

open(os.path.join(AQUI, "dibujo.svg"), "w", encoding="utf-8", newline="\n").write(
    '<svg xmlns="http://www.w3.org/2000/svg" width="320" height="200" viewBox="0 0 320 200">\n'
    '<rect width="320" height="200" fill="#f6f1e7"/>\n'
    '<circle cx="80" cy="100" r="56" fill="#2563eb"/>\n'
    '<path d="M160 160 L220 40 L280 160 Z" fill="#e11d48" stroke="#111827" stroke-width="4"/>\n'
    '<rect x="20" y="170" width="280" height="12" rx="6" fill="#16a34a" opacity="0.8"/>\n'
    '</svg>\n')

def pdf(paginas):
    objs = []
    def add(b): objs.append(b); return len(objs)
    font = add(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")
    kids = []
    pages_id = len(objs) + 1 + 2 * len(paginas)  # se crea al final
    for texto in paginas:
        cont = (b"0.15 0.39 0.92 rg 72 600 200 120 re f\n0 0 0 rg BT /F1 28 Tf 72 680 Td (" + texto.encode("latin-1") + b") Tj ET\n"
                b"BT /F1 14 Tf 72 560 Td (Fecha: 15/07/2025  Importe: 1.234,56 EUR) Tj ET\n")
        c = add(b"<< /Length %d >>\nstream\n" % len(cont) + cont + b"\nendstream")
        kids.append(add(b"<< /Type /Page /Parent %d 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 %d 0 R >> >> /Contents %d 0 R >>" % (pages_id, font, c)))
    assert add(b"<< /Type /Pages /Kids [" + b" ".join(b"%d 0 R" % k for k in kids) + b"] /Count %d >>" % len(kids)) == pages_id
    cat = add(b"<< /Type /Catalog /Pages %d 0 R >>" % pages_id)
    out = bytearray(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n"); offs = []
    for i, o in enumerate(objs, 1):
        offs.append(len(out)); out += b"%d 0 obj\n" % i + o + b"\nendobj\n"
    x = len(out)
    out += b"xref\n0 %d\n0000000000 65535 f \n" % (len(objs) + 1) + b"".join(b"%010d 00000 n \n" % v for v in offs)
    out += b"trailer\n<< /Size %d /Root %d 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (len(objs) + 1, cat, x)
    return bytes(out)

open(os.path.join(AQUI, "documento.pdf"), "wb").write(pdf(["Factura 2025", "Pagina 2"]))

def jxl():
    """JPEG XL sin pérdidas (distancia 0) del castillo con su transparencia: el código suelto (FF 0A, como lo escribe
    libjxl) y el mismo código en su caja ISOBMFF (firma «JXL », ftyp y jxlc), que es como lo guardan muchos programas.
    Los dos se tienen que abrir igual píxel a píxel que el PNG."""
    suelto = os.path.join(AQUI, "castillo.jxl")
    subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-i", os.path.join(AQUI, "..", "imagenes", "openmoji_castillo.png"),
                    "-pix_fmt", "rgba", "-c:v", "libjxl", "-distance", "0", "-effort", "7", suelto], check=True)
    cs = open(suelto, "rb").read()
    assert cs[:2] == b"\xff\x0a", "libjxl no escribió el código suelto"
    caja = lambda t, d: struct.pack(">I", 8 + len(d)) + t + d
    open(os.path.join(AQUI, "castillo_caja.jxl"), "wb").write(b"\0\0\0\x0cJXL \r\n\x87\n" + caja(b"ftyp", b"jxl \0\0\0\0jxl ") + caja(b"jxlc", cs))

jxl()
print("hecho:", sorted(f for f in os.listdir(AQUI) if f != "generar.py"))
