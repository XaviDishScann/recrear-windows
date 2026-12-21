"""Prepara muestras locales de una línea con FreeType y RAQM. No instala ni descarga fuentes."""
import argparse
from collections import Counter, defaultdict
import json
import os
from pathlib import Path
import random
import re

from fontTools.ttLib import TTFont
from PIL import Image, ImageDraw, ImageFont, features


# La etiqueta usa ISO 15924. Las expresiones de prueba no incluyen cifras latinas
# para que las familias específicas de otra escritura también puedan participar.
FRASES = {
    "Latn": "Edición y diseño",
    "Cyrl": "Книга и школа",
    "Grek": "Βιβλία και φως",
    "Armn": "Գիրք և գրիչ",
    "Geor": "ქართული ენა",
    "Arab": "الكتاب الجديد",
    "Hebr": "ספרים חדשים",
    "Deva": "किताब और कलम",
    "Beng": "বই ও কলম",
    "Thai": "หนังสือใหม่",
    "Taml": "புதிய புத்தகம்",
    "Gujr": "નવું પુસ્તક",
    "Guru": "ਨਵੀਂ ਕਿਤਾਬ",
    "Mlym": "പുതിയ പുസ്തകം",
    "Knda": "ಹೊಸ ಪುಸ್ತಕ",
    "Telu": "కొత్త పుస్తకం",
    "Sinh": "අලුත් පොත",
    "Khmr": "សៀវភៅថ្មី",
    "Ethi": "አዲስ መጽሐፍ",
    "Hani": "春天的花园",
    "Hang": "봄의 정원",
    "Kana": "はるのにわ",
}

# Series separadas de las frases usadas para localizar el problema de dirección.
SERIES = {
    "original": FRASES,
    "reserva": {"Arab": "صُنِعَ فِي مِصْر", "Hebr": "בוקר טוב לכולם", "Latn": "Oficina 17, café"},
    "numeros": {"Arab": "طلب 128 جديد", "Hebr": "מספר 530 חדש", "Latn": "Pago 128 pendiente"},
}


def sistema():
    if os.name == "nt":
        yield Path(os.environ.get("WINDIR", "C:/Windows")) / "Fonts"
        if "LOCALAPPDATA" in os.environ:
            yield Path(os.environ["LOCALAPPDATA"]) / "Microsoft/Windows/Fonts"
    else:
        yield from (Path("/usr/share/fonts"), Path("/usr/local/share/fonts"),
                    Path.home()/".fonts", Path.home()/".local/share/fonts")


def caras(dirs, catalogo):
    archivos = sorted({p for d in dirs for p in d.rglob("*")
                       if p.suffix.lower() in (".ttf", ".otf", ".ttc") and p.is_file()})
    for p in archivos:
        with p.open("rb") as f:
            cab = f.read(12)
        n = min(64, int.from_bytes(cab[8:12], "big")) if cab[:4] == b"ttcf" else 1
        for i in range(n):
            with TTFont(p, fontNumber=i, lazy=True) as f:
                nombre = f["name"].getDebugName(16) or f["name"].getDebugName(1)
                if not nombre or "OS/2" not in f:
                    continue
                tabla = f["OS/2"]
                peso = min(900, max(100, (tabla.usWeightClass + 50) // 100 * 100))
                it = bool(tabla.fsSelection & 0x201 or f["head"].macStyle & 2)
                yield p, i, nombre.strip(), peso, it, f.getBestCmap() or {}
    if catalogo:
        for meta in sorted(catalogo.glob("*/metadata.json")) + sorted(catalogo.glob("*/package/metadata.json")):
            nombre = json.loads(meta.read_text(encoding="utf8"))["family"]
            for p in sorted((meta.parent/"files").glob("*.woff2")):
                m = re.search(r"-latin-(\d+)-(normal|italic)\.woff2$", p.name)
                if m:
                    with TTFont(p, lazy=True) as f:
                        yield p, 0, nombre, int(m[1]), m[2] == "italic", f.getBestCmap() or {}


def dibujar(p, idx, tam, texto, salida):
    font = ImageFont.truetype(str(p), tam, index=idx, layout_engine=ImageFont.Layout.RAQM)
    l, a, r, b = font.getbbox(texto)
    img = Image.new("RGB", (r-l+2*tam, b-a+2*tam), "white")
    ImageDraw.Draw(img).text((tam-l, tam-a), texto, fill=(24, 24, 24), font=font)
    img.save(salida)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("salida", type=Path)
    ap.add_argument("--carpeta", action="append", default=[], type=Path)
    ap.add_argument("--catalogo", type=Path)
    ap.add_argument("--sistema", action="store_true")
    ap.add_argument("--por-escritura", type=int, default=4, help="0 incluye todas las caras compatibles")
    ap.add_argument("--tam", type=int, default=32)
    ap.add_argument("--escritura", action="append", choices=sorted(FRASES), help="repetible. Todas por defecto")
    ap.add_argument("--serie", choices=sorted(SERIES), default="original")
    ap.add_argument("--anexo", help="Muestra adicional de glifos a la derecha de la frase lógica")
    args = ap.parse_args()
    if args.por_escritura < 0 or not 8 <= args.tam <= 192:
        ap.error("Tamaño de 8 a 192 px y cupo no negativo")
    if not features.check("raqm"):
        ap.error("Pillow requiere soporte RAQM")
    if any(not p.is_dir() for p in args.carpeta) or (args.catalogo and not args.catalogo.is_dir()):
        ap.error("Directorio de fuentes inexistente")
    dirs = args.carpeta + ([d for d in sistema() if d.is_dir()] if args.sistema else [])
    anexo = " " + args.anexo if args.anexo else ""
    muestras_pedidas = {s: t + anexo for s, t in SERIES[args.serie].items()
                        if not args.escritura or s in args.escritura}
    grupos = defaultdict(list)
    vistas = set()
    for p, idx, fam, peso, it, cmap in caras(dirs, args.catalogo):
        if (fam.casefold(), peso, it) in vistas:
            continue
        vistas.add((fam.casefold(), peso, it))
        for script, frase in muestras_pedidas.items():
            if all(c.isspace() or cmap.get(ord(c)) for c in frase):
                grupos[script].append((p, idx, fam, peso, it))
    if not grupos:
        ap.error("No se encontró ninguna cara con las coberturas indicadas")
    args.salida.mkdir(parents=True, exist_ok=False)
    muestras = []
    for script, opciones in sorted(grupos.items()):
        random.Random("recrear-1-" + script).shuffle(opciones)
        # Primero representar los cortes habituales disponibles, sin consultar el motor.
        uso = Counter()
        for _ in range(min(args.por_escritura or len(opciones), len(opciones))):
            item = min(opciones, key=lambda o: (uso[o[3:]], min(abs(o[3]-400), abs(o[3]-700)), uso[o[2]]))
            opciones.remove(item)
            p, idx, fam, peso, it = item
            uso[(peso, it)] += 1
            uso[fam] += 1
            t = muestras_pedidas[script]
            nombre = f"{len(muestras):06d}.png"
            dibujar(p, idx, args.tam, t, args.salida/nombre)
            muestras.append(dict(archivo=nombre, texto=t, familia=fam, peso=peso, cursiva=it, escritura=script))
    (args.salida/"muestra.json").write_text(json.dumps(muestras, ensure_ascii=False, indent=1), encoding="utf8")
    print(f"{len(muestras)} líneas, {len(grupos)} escrituras, {len(vistas)} caras inventariadas")
    print("Sin cobertura:", ", ".join(sorted(set(muestras_pedidas)-grupos.keys())) or "ninguna")


if __name__ == "__main__":
    main()
