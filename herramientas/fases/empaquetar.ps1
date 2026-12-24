param(
    [string]$Salida = "$PSScriptRoot\..\..\salida\optico-desarrollo",
    [string]$Python = "$PSScriptRoot\..\..\salida\venv\Scripts\python.exe"
)
$ErrorActionPreference = 'Stop'
$base = [IO.Path]::GetFullPath("$PSScriptRoot\..\..\salida")
$Salida = [IO.Path]::GetFullPath($Salida)
if (Test-Path -LiteralPath "$Salida\optico") {
    throw "El directorio del auxiliar ya existe. Elija otra carpeta de salida."
}
$anterior = $env:PYTHONPATH
try {
    $env:PYTHONPATH = $PSScriptRoot
    & $Python -B -m PyInstaller --log-level WARN --workpath "$base\optico-build" --specpath "$base\optico-spec" --distpath $Salida --onedir --noupx --console --copy-metadata pillow --copy-metadata scipy --name optico --paths $PSScriptRoot "$PSScriptRoot\optico.py"
    if ($LASTEXITCODE -ne 0) { throw "Fallo de PyInstaller" }
} finally {
    $env:PYTHONPATH = $anterior
}
Get-FileHash -Algorithm SHA256 -LiteralPath "$Salida\optico\optico.exe"
