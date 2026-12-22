<#
.SYNOPSIS
  Prepara los cuatro accesos de Recrear en Windows. Requiere Python 3.12 x64.
  Los modelos y el entorno de Python se guardan junto a la aplicación, en salida.
#>
param([switch]$CatalogoAmpliado, [switch]$SoloAccesos)
$ErrorActionPreference = 'Stop'
$raiz = Split-Path -Parent $PSScriptRoot
$taller = Join-Path $PSScriptRoot 'taller'
$salida = Join-Path $raiz 'salida'
$venv = Join-Path $salida 'venv'
$python = Join-Path $venv 'Scripts\python.exe'
$app = Join-Path $salida 'Recrear-local'
if (-not (Test-Path -LiteralPath (Join-Path $app 'Recrear.exe'))) { $app = $raiz }
foreach ($exe in 'Recrear.exe','LeerPagina.exe') {
    if (-not (Test-Path -LiteralPath (Join-Path $app $exe))) {
        throw 'Ejecuta el instalador de Recrear o abre el paquete portable completo antes de preparar el Taller.'
    }
}
function Invoke-PythonTaller([string[]]$opciones) {
    & $python -X utf8 -E -s -B @opciones
    if ($LASTEXITCODE) { throw "Error al preparar el Taller ($opciones)." }
}
function Install-DependenciaTaller([string]$destino, [string]$paquete) {
    $dir = Join-Path $salida "recursos\$destino"
    $nombre, $version = $paquete.Split('==', [StringSplitOptions]::RemoveEmptyEntries)
    if (-not (Test-Path -LiteralPath (Join-Path $dir "$nombre-$version.dist-info\METADATA"))) {
        Invoke-PythonTaller @('-m','pip','install','--target',$dir,'--only-binary=:all:','--no-deps',$paquete)
    }
}
if (-not $SoloAccesos) {
    if (-not (Test-Path -LiteralPath $python)) {
        if (Get-Command py.exe -ErrorAction SilentlyContinue) {
            & py.exe -3.12 -m venv $venv
        } else {
            & python.exe -c 'import sys;sys.exit(sys.version_info[:2]!=(3,12))'
            if ($LASTEXITCODE) { throw 'Se necesita Python 3.12 x64 con Tcl/Tk.' }
            & python.exe -m venv $venv
        }
        if ($LASTEXITCODE) { throw 'No se pudo crear el entorno de Python 3.12.' }
    }
    Invoke-PythonTaller @('-m','pip','install','--only-binary=:all:','-r',(Join-Path $taller 'requirements.txt'))
    Install-DependenciaTaller 'pub\modelos\deps' 'openvino==2026.5.1'
    Install-DependenciaTaller 'bhl\tesserocr' 'tesserocr==2.13.0'
    Install-DependenciaTaller 'metricas' 'rapidfuzz==4.0.1'
    foreach ($modulo in 'idiomas','tablas_modelos','pdf_margenes','historico_modelos','instalar_palabras') {
        Invoke-PythonTaller @((Join-Path $taller "$modulo.py"))
    }
    if ($CatalogoAmpliado) {
        foreach ($modulo in 'catalogo_fuentes','fuentes_importar') {
            Invoke-PythonTaller @((Join-Path $taller "$modulo.py"))
        }
    }
}
& (Join-Path $taller 'accesos.ps1')
Write-Host "Los accesos del Taller están en $app"
