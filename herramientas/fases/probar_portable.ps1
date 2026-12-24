# Prueba de integracion de Piezas. El Python del taller solo lee los resultados.
param(
    [string]$Carpeta = "$PSScriptRoot\..\..\salida\optico-desarrollo",
    [string]$Python = "$PSScriptRoot\..\..\salida\venv\Scripts\python.exe"
)
$ErrorActionPreference = 'Stop'
$app = (Resolve-Path -LiteralPath "$Carpeta\Recrear.exe").Path
$motor = (Resolve-Path -LiteralPath "$Carpeta\optico\optico.exe").Path
$imagen = (Resolve-Path -LiteralPath "$Carpeta\Ejemplos\Piezas.png").Path
$guia = (Resolve-Path -LiteralPath "$Carpeta\Ejemplos\Piezas-limites.png").Path
$Python = (Resolve-Path -LiteralPath $Python).Path
$raiz = [IO.Path]::GetFullPath("$PSScriptRoot\..\..\..\output\fases")
$salida = Join-Path $raiz ("portable-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $salida | Out-Null
Write-Host "Prueba en $salida"

function Invoke-PruebaOptica([string]$Nombre, [string]$Programa, [string[]]$Opciones) {
    $parametros = @{
        FilePath = $Programa
        ArgumentList = ($Opciones | ForEach-Object { '"' + $_ + '"' }) -join ' '
        WorkingDirectory = $salida
        RedirectStandardOutput = "$salida\$Nombre.log"
        RedirectStandardError = "$salida\$Nombre.err"
    }
    $proceso = Start-Process @parametros -WindowStyle Hidden -PassThru -Wait
    if ($proceso.ExitCode -ne 0) {
        $detalle = Get-Content -LiteralPath "$salida\$Nombre.err" -Raw -Encoding UTF8
        throw "Fallo en $Nombre (codigo $($proceso.ExitCode)). $detalle"
    }
}

# Simula una instalacion sin Python, compiladores ni bibliotecas del taller en PATH.
$entorno = $env:Path, $env:PYTHONHOME, $env:PYTHONPATH, $env:TEMP, $env:TMP
try {
    $env:Path = "$env:SystemRoot\System32;$env:SystemRoot"
    $env:PYTHONHOME = $env:PYTHONPATH = $null
    $env:TEMP = $env:TMP = $salida
    Invoke-PruebaOptica analizar $motor @('--analizar', $imagen, "$salida\analisis")
    Invoke-PruebaOptica auxiliar $motor @($imagen, "$salida\regiones.png")
    Invoke-PruebaOptica comparar $app @('--comparar-limites', $imagen, $guia, "$salida\comparar.json", 32, 'optico', 1)
    Invoke-PruebaOptica puente $app @('--comparar-limites', $imagen, "$salida\analisis\etiquetas.png", "$salida\puente.json", 32, 'optico', 1)
    Invoke-PruebaOptica medir $app @('--medir-optico', $imagen, "$salida\medir.json", 32, 1)
    Invoke-PruebaOptica capas $app @('--capas-optico', $imagen, "$salida\Piezas.psd", 32, 1)
} finally {
    $env:Path, $env:PYTHONHOME, $env:PYTHONPATH, $env:TEMP, $env:TMP = $entorno
}

# Verificacion independiente, sin importar el motor de segmentacion.
@'
import json
import sys
from pathlib import Path

import cv2
import numpy as np
from PIL import Image

sys.path.insert(0, sys.argv[1])
from registro import Registro, huella

imagen, salida = map(Path, sys.argv[2:])
analisis = salida / "analisis"

def leer(ruta):
    return cv2.imdecode(np.fromfile(ruta, dtype=np.uint8), cv2.IMREAD_UNCHANGED)

def informe(nombre):
    return json.loads((salida / nombre).read_text(encoding="utf-8"))

original = leer(imagen)
rgba = cv2.cvtColor(original, cv2.COLOR_BGR2RGBA)
etiquetas = leer(analisis / "etiquetas.png")
assert etiquetas.dtype == np.uint16 and etiquetas.shape == original.shape[:2], "PNG de etiquetas incorrecto"
assert (salida / "auxiliar.log").read_bytes().strip() == b"optico", "Protocolo del auxiliar"
regiones = leer(salida / "regiones.png")
assert regiones.dtype == np.uint16 and np.array_equal(etiquetas, regiones), "El auxiliar dio dos mapas diferentes"

sesion = Registro.abrir(analisis / "sesion.npz", huella(original))
assert np.array_equal(sesion.actual, etiquetas), "La sesion no recupera las etiquetas"
assert sesion.cursor == len(sesion.pasos) >= 8, "Historial incompleto"
while sesion.cursor:
    sesion.deshacer()
assert np.array_equal(sesion.actual, sesion.base), "Fallo al deshacer"
for _ in sesion.pasos:
    sesion.rehacer()
assert np.array_equal(sesion.actual, etiquetas), "Fallo al rehacer"

medir = informe("medir.json")
comparar = informe("comparar.json")
puente = informe("puente.json")
assert medir["metodo"] == "\u00d3ptico experimental" and medir["paso"] == 1, medir
assert (medir["alto"], medir["ancho"]) == etiquetas.shape, medir
assert medir["regiones"] == np.unique(etiquetas).size and 1 < medir["capas"] <= 32, medir
assert medir["distintos"] == medir["sin_cubrir"] == medir["solapados"] == 0, medir
assert medir["sha256_rgba"] == huella(rgba), "La recomposicion cambia el original"
for resultado in (puente, comparar):
    assert all(resultado[k] == v for k, v in medir.items()), "Las mediciones no reproducen las mismas capas"
    assert resultado["tolerancia_px"] == 0 and resultado["evaluable"], "Medicion de limites invalida"
assert puente["sha256_etiquetas_referencia"] == huella(etiquetas.astype(">u2")), "Etiquetas de referencia"
assert puente["tp"] > 0 and puente["fp"] == puente["fn"] == 0, "Rust y el analisis discrepan en los limites"
with Image.open(salida / "Piezas.psd") as psd:
    assert psd.format == "PSD" and psd.n_frames == medir["capas"], "Capas del PSD"
    assert np.array_equal(np.asarray(psd.convert("RGBA")), rgba), "El compuesto del PSD cambia el original"

resumen = dict(medir, pasos=sesion.cursor, f1_puente_pct=puente["f1_exacto_pct"],
               f1_piezas_pct=comparar["f1_exacto_pct"], f1_interior_piezas_pct=comparar["f1_interior_pct"])
with (salida / "verificado.json").open("x", encoding="utf-8") as destino:
    json.dump(resumen, destino, ensure_ascii=False, indent=2)
'@ | & $Python -I -B - $PSScriptRoot $imagen $salida
if ($LASTEXITCODE -ne 0) { throw "La verificacion de los resultados fallo. Revisa $salida" }
Get-Content -LiteralPath "$salida\verificado.json" -Raw -Encoding UTF8
