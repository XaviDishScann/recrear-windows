"""Instalación local opcional de fuentes de autores desde paquetes verificados.

Se conservan las licencias por familia. El catálogo no forma parte del paquete
redistribuible y sus archivos no se instalan como fuentes de Windows.
"""
import io
import json
import re
import tarfile
import zipfile
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory
from urllib.request import urlopen

from PIL import ImageFont

BASE = Path(__file__).resolve().parents[2] / 'salida' / 'catalogo-fuentes'
BE = 'https://raw.githubusercontent.com/bettergui/BeVietnam/6ca12db785fc3903596b62165a22cffdf513e100/'
GS = 'gsfonts-8.11+urwcyr1.0.7~pre44/'
FS = 'https://www.fontsquirrel.com/fonts/download/'
# Se leen únicamente los miembros indicados y solo tras verificar el paquete completo.
PAQUETES = [
    ('bevietnam', BE + 'ttf/BeVietnam-Regular.ttf',
     'c3bc8ded46b0b6bc1dd8d0bd2bca7c5adf10a2908974ff7cfefb2b41df5d7cf2', 'OFL-1.1',
     {'normal.ttf': None}),
    ('bebaszip', FS + 'Bebas',
     '940994f5fa070a2446bba932a8ddcb7c5a468d415a9def722de7eb25588f6037', 'Flat-it',
     {'normal.ttf': 'Bebas-Regular.ttf', 'LICENSE': 'Flat-it License.txt'}),
    ('fontsquirrelc', FS + 'caviar-dreams',
     '0438e53c159fd4d4e5326cca0c0a8ac1582dbed3367778ff69f17bfb6331ea81', 'Nymphont',
     {'normal.ttf': 'CaviarDreams.ttf', 'LICENSE': 'Nymphont License.txt'}),
    ('fontsquirrel-other', FS + 'Komika-Axis',
     'f5a8e5a9bc143ebee9030dd0e606be7761dea16589dfb9ee84050b4a66076a0f', 'Apostrophic Labs',
     {'normal.ttf': 'KOMIKAX_.ttf', 'LICENSE': 'Apostrophic Labs License.txt'}),
    ('crimsonzip', 'https://fontlibrary.org/assets/downloads/crimson/359e12d7600fdc38fc62d18b5d8644ed/crimson.zip',
     '9eb3a878025f94b3774fb79afda3c2aefbf07a2cdc10031cacf6ddcbd4ac24ee', 'OFL-1.1',
     {'normal.otf': 'Crimson-master/Desktop Fonts/OTF/Crimson-Roman.otf',
      'LICENSE': 'Crimson-master/LICENSE.txt'}),
    ('gs', 'https://deb.debian.org/debian/pool/main/g/gsfonts/gsfonts_8.11+urwcyr1.0.7~pre44.orig.tar.gz',
     '9f2a598998bf05e023546ac981aa2a857aa1635d2e0e3020a3c3004ad564dc00', 'GPL, ver README',
     {'normal.pfb': GS+'n022003l.pfb', 'normal.afm': GS+'n022003l.afm',
      'LICENSE': GS+'COPYING', 'README': GS+'README'}),
    ('utopiazip', 'https://mirrors.ctan.org/fonts/utopia.zip',
     'f979ba4508530e0e2e50225f205c5e23d297c29c68af712f2b913c46b1bb8ad0', 'Adobe Utopia / TUG',
     {'normal.pfb': 'utopia/putr8a.pfb', 'normal.afm': 'utopia/putr8a.afm',
      'LICENSE': 'utopia/LICENSE-utopia.txt', 'README': 'utopia/README-utopia.txt'}),
    ('ghastlyzip', 'https://sinisterfonts.com/DL2023/ghastlypanicfont.zip',
     '0819d955474a9d080edc2a70e0c939ff79a304fcd66470ed378138bc752360f0', 'Sinister Fonts, Chad Savage',
     {'normal.ttf': 'Font1/Ghastly Panic.ttf', 'LICENSE': 'Font1/Ghastly_Panic_Font_Info_and_ReadMe.txt'}),
]


def verificar(origen, nombre, huella):
    contenido = (origen / nombre).read_bytes()
    if sha256(contenido).hexdigest() != huella:
        raise ValueError(f'Ha cambiado el original de {nombre}')
    return contenido


def instalar(origen, destino):
    indice = []
    for key, url, huella, licencia, miembros in PAQUETES:
        datos = verificar(origen, key, huella)
        if key == 'bevietnam':
            copia = {'normal.ttf': datos, 'LICENSE': verificar(
                origen, 'beofl', '9c65e2cd8db9a33f13865fb2402a3974db45e83856774cb2cd87c489e66d4d34')}
        elif key == 'gs':
            with tarfile.open(fileobj=io.BytesIO(datos)) as t:
                copia = {k: t.extractfile(v).read() for k, v in miembros.items()}
        else:
            with zipfile.ZipFile(io.BytesIO(datos)) as z:
                copia = {k: z.read(v) for k, v in miembros.items()}
        archivo = next(k for k in copia if k.endswith(('.ttf', '.otf', '.pfb')))
        f = ImageFont.truetype(io.BytesIO(copia[archivo]), 64)
        familia, estilo = f.getname()
        if not f.getmask('Hgj').getbbox() or not copia['LICENSE'].strip():
            raise ValueError(f'Paquete incompleto en {key}')
        slug = re.sub('[^a-z0-9]', '', familia.casefold())
        if not slug or any(entrada['id'] == slug for entrada in indice):
            raise ValueError(f'Identificador inválido o duplicado en {key}')
        carpeta = destino / slug
        carpeta.mkdir(parents=True, exist_ok=True)
        for nombre, archivo_bytes in copia.items():
            ruta = carpeta / nombre
            if ruta.exists() and ruta.read_bytes() != archivo_bytes:
                raise ValueError(f'Ya existe otro archivo en {ruta}')
            if not ruta.exists():
                ruta.write_bytes(archivo_bytes)
        indice.append(dict(id=slug, family=familia, style=estilo, archivo=archivo, fuente=url,
                           original=miembros[archivo], sha256_paquete=huella,
                           sha256=sha256(copia[archivo]).hexdigest(), licencia=licencia,
                           url_licencia=BE+'OFL.txt' if key == 'bevietnam' else url,
                           sha256_licencia=sha256(copia['LICENSE']).hexdigest()))
    tmp = destino / 'indice.tmp'
    tmp.write_text(json.dumps(indice, ensure_ascii=False, indent=2), encoding='utf8')
    tmp.replace(destino / 'indice.json')
    return indice


def preparar():
    destino = BASE / 'autores'
    if (destino / 'indice.json').is_file():
        entradas = json.loads((destino / 'indice.json').read_bytes())
        if len(entradas) == len(PAQUETES) and all(
            re.fullmatch('[a-z0-9]{1,90}', q['id'])
            and q['archivo'] in ('normal.ttf', 'normal.otf', 'normal.pfb')
            and verificar(destino / q['id'], q['archivo'], q['sha256'])
            and verificar(destino / q['id'], 'LICENSE', q['sha256_licencia'])
            for q in entradas
        ):
            return entradas
    with TemporaryDirectory(prefix='recrear-autores-') as tmp:
        origen = Path(tmp)
        recursos = [(k, url, firma) for k, url, firma, _, _ in PAQUETES]
        recursos.append(('beofl', BE + 'OFL.txt', '9c65e2cd8db9a33f13865fb2402a3974db45e83856774cb2cd87c489e66d4d34'))
        for nombre, url, firma in recursos:
            with urlopen(url, timeout=90) as respuesta:
                datos = respuesta.read(64 * 1024**2)
            if sha256(datos).hexdigest() != firma:
                raise ValueError(f'Archivo de origen distinto para {nombre}.')
            (origen / nombre).write_bytes(datos)
        return instalar(origen, destino)


if __name__ == '__main__':
    for item in preparar():
        print(item['family'], item['style'], item['licencia'])
