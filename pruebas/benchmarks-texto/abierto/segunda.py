"""Genera una segunda línea de cada caso conservando la etiqueta original."""
import argparse
import json
from pathlib import Path

from generar import caras, sistema, dibujar

SEGUNDA = {
    "Arab": "اللغة العربية",
    "Armn": "Բարի լույս",
    "Beng": "বাংলা ভাষা",
    "Cyrl": "Свет и тень",
    "Deva": "नया दिन",
    "Ethi": "ሰላም ዓለም",
    "Geor": "ახალი დღე",
    "Grek": "Καλή μέρα",
    "Gujr": "ગુજરાતી ભાષા",
    "Guru": "ਪੰਜਾਬੀ ਭਾਸ਼ਾ",
    "Hebr": "אור השמש",
    "Khmr": "ភាសាខ្មែរ",
    "Knda": "ಕನ್ನಡ ಭಾಷೆ",
    "Latn": "Viajó en avión",
    "Mlym": "മലയാള ഭാഷ",
    "Sinh": "සිංහල භාෂාව",
    "Taml": "தமிழ் மொழி",
    "Telu": "తెలుగు భాష",
    "Thai": "ภาษาไทย",
    "Hang": "骨直令返海邊 Wi1",
    "Hani": "骨直令返海邊 Wi1",
    "Kana": "骨直令返海邊 Wi1",
}


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("primera", type=Path)
    ap.add_argument("salida", type=Path)
    ap.add_argument("--carpeta", action="append", default=[], type=Path)
    ap.add_argument("--catalogo", type=Path)
    ap.add_argument("--sistema", action="store_true")
    ap.add_argument("--tam", type=int, default=37)
    ap.add_argument("--frase", help="Usar el mismo grupo de glifos en todas las escrituras")
    args = ap.parse_args()
    if not 8 <= args.tam <= 192:
        ap.error("Tamaño de 8 a 192 px")
    casos = json.loads((args.primera/"muestra.json").read_text(encoding="utf8"))
    dirs = args.carpeta + ([d for d in sistema() if d.is_dir()] if args.sistema else [])
    pendientes = set(range(len(casos)))
    args.salida.mkdir(parents=True, exist_ok=False)
    for p, idx, fam, peso, it, cmap in caras(dirs, args.catalogo):
        for i in sorted(pendientes):
            c = casos[i]
            if (fam, peso, it) != (c["familia"], c["peso"], c["cursiva"]):
                continue
            texto = args.frase or SEGUNDA[c["escritura"]]
            if all(ch.isspace() or cmap.get(ord(ch)) for ch in texto):
                c["archivo"] = f"{i:06d}.png"
                c["texto"] = texto
                dibujar(p, idx, args.tam, texto, args.salida/c["archivo"])
                pendientes.remove(i)
        if not pendientes:
            break
    if pendientes:
        ap.error(f"Faltan fuentes o glifos en casos {sorted(pendientes)}")
    (args.salida/"muestra.json").write_text(json.dumps(casos, ensure_ascii=False, indent=1), encoding="utf8")
    print(f"{len(casos)} pares de líneas")


if __name__ == "__main__":
    main()
