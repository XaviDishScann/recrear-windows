"""Distingue el entorno de desarrollo de la instalación de Recrear."""
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SALIDA = ROOT / 'salida'


def directorio_programa(raiz):
    local = raiz / 'salida/Recrear-local'
    for carpeta in (local, raiz):
        if all((carpeta / nombre).is_file() for nombre in ('Recrear.exe', 'LeerPagina.exe')):
            return carpeta
    # El aprovisionamiento del proyecto puede preceder a la compilación.
    return local


PROGRAMA = directorio_programa(ROOT)

if __name__ == '__main__':
    # La ruta relativa evita depender de la página de códigos de PowerShell.
    print(PROGRAMA.relative_to(ROOT))
