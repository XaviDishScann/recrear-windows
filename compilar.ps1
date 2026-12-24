<#
.SYNOPSIS
  Compila Recrear para Windows x64. Prepara entrega\ con el programa,
  las herramientas, el archivo portable y el instalador si hay NSIS.
.EXAMPLE
  .\compilar.ps1
.EXAMPLE
  .\compilar.ps1 -SinAvx2
.EXAMPLE
  .\compilar.ps1 -SinAvx2 -SoloCompilar
.EXAMPLE
  .\compilar.ps1 -MotorSolapes 'D:\motores\motor' -MotorOptico 'D:\motores\optico'
#>
param(
    [switch]$SinAvx2,
    [switch]$SoloCompilar,
    [string]$MotorSolapes = (Join-Path $PSScriptRoot 'codigo\solapes\target\dist\motor'),
    [string]$MotorOptico = (Join-Path $PSScriptRoot 'salida\optico-desarrollo\optico')
)
$ErrorActionPreference = 'Stop'

function Resolve-MotorRecrear([string]$Carpeta, [string]$Nombre, [string]$Parametro, [bool]$Explicito) {
    if ([string]::IsNullOrWhiteSpace($Carpeta)) { throw "Falta la ruta de -$Parametro." }
    if (-not (Test-Path -LiteralPath $Carpeta -PathType Container)) {
        if ($Explicito) { throw "No se encontró la carpeta de -$Parametro en $Carpeta." }
        return
    }
    $ruta = (Resolve-Path -LiteralPath $Carpeta).ProviderPath
    $exe = Join-Path $ruta "$Nombre.exe"
    $datos = Join-Path $ruta '_internal'
    if (-not (Test-Path -LiteralPath $exe -PathType Leaf) -or (Get-Item -LiteralPath $exe).Length -eq 0 -or
        -not (Test-Path -LiteralPath $datos -PathType Container) -or
        -not (Get-ChildItem -LiteralPath $datos -Filter 'python3*.dll' -File | Where-Object { $_.Length -gt 0 })) {
        throw "Paquete incompleto para -$Parametro en $ruta. Se requiere $Nombre.exe y _internal con las bibliotecas de Python."
    }
    return $ruta
}

function Invoke-CargoRecrear([string]$carpeta, [string[]]$opciones) {
    Push-Location -LiteralPath (Join-Path $PSScriptRoot $carpeta)
    try {
        & cargo.exe @opciones
        if ($LASTEXITCODE -ne 0) { throw "Falló Cargo en $carpeta ($opciones)." }
    } finally {
        Pop-Location
    }
}

function Build-Recrear([string]$destino, [switch]$ConLector) {
    $base = @('build', '--release', '--locked', '--target-dir', $destino)
    $cli = @()
    foreach ($nombre in $binarios) { $cli += @('--bin', $nombre) }
    Invoke-CargoRecrear 'codigo\nucleo' ($base + $cli)
    $app = @('--bin', 'recrear-app')
    if ($ConLector) { $app += @('--example', 'leer_detalle') }
    Invoke-CargoRecrear 'codigo\app' ($base + $app)
}

function Test-RecursosRecrear {
    foreach ($archivo in @('tessdata\eng.traineddata', 'tessdata\spa.traineddata',
            'modelos\latin_rec.onnx', 'modelos\latin_dict.txt', 'modelos\det.onnx', 'modelos\migan.onnx',
            'modelos\LICENSE-MI-GAN.txt', 'modelos\README-PP-OCRv5.md', 'modelos\README-PP-OCRv5-det.md')) {
        if (-not (Test-Path -LiteralPath (Join-Path 'entrega' $archivo) -PathType Leaf)) { return $false }
    }
    foreach ($linea in Get-Content -LiteralPath 'codigo\texto\fuentes_app.txt' -Encoding UTF8) {
        if ($linea -match '^@fontsource/([^@]+)@') {
            $familia = Join-Path 'entrega\fuentes' $Matches[1]
            if (-not (Test-Path -LiteralPath "$familia\metadata.json" -PathType Leaf) -or
                -not (Test-Path -Path "$familia\files\*.woff2" -PathType Leaf)) { return $false }
        }
    }
    return $true
}

$binarios = @('recrear', 'recrear_pm', 'recrear_zip')
# Resolver rutas relativas desde la carpeta de quien invoca el script.
if (-not $SoloCompilar -or $PSBoundParameters.ContainsKey('MotorSolapes') -or $PSBoundParameters.ContainsKey('MotorOptico')) {
    $MotorSolapes = Resolve-MotorRecrear $MotorSolapes 'motor' 'MotorSolapes' $PSBoundParameters.ContainsKey('MotorSolapes')
    $MotorOptico = Resolve-MotorRecrear $MotorOptico 'optico' 'MotorOptico' $PSBoundParameters.ContainsKey('MotorOptico')
    if ($MotorOptico -and -not $MotorSolapes) {
        if ($PSBoundParameters.ContainsKey('MotorOptico')) { throw 'El motor óptico requiere también -MotorSolapes.' }
        Write-Warning 'Se omite el motor óptico detectado porque falta Solapes.'
        $MotorOptico = $null
    }
}
$pathPrevio = $env:PATH
$compiladorPrevio = $env:CC_x86_64_pc_windows_msvc
$toolchainPrevio = $env:CMAKE_TOOLCHAIN_FILE
$jpegPrevio = $env:TURBOJPEG_SOURCE
$opcionesPrevias = $env:RUSTFLAGS
Push-Location -LiteralPath $PSScriptRoot
try {
    foreach ($dir in @("$env:ProgramFiles\LLVM\bin", "$env:ProgramFiles\NASM",
            "$env:LOCALAPPDATA\bin\NASM", "$env:USERPROFILE\.cargo\bin")) {
        if (Test-Path -LiteralPath $dir) { $env:PATH = "$dir;$env:PATH" }
    }
    $requisitos = @('cargo', 'rustc', 'cmake', 'clang-cl', 'nasm')
    if (-not $SoloCompilar) { $requisitos += @('python', 'llvm-readobj') }
    foreach ($programa in $requisitos) {
        if (-not (Get-Command "$programa.exe" -ErrorAction SilentlyContinue)) {
            throw "Falta $programa. Consulta las instrucciones de compilación de Recrear."
        }
    }
    $version = (rustc.exe --version) -replace '^rustc (\d+\.\d+).*$', '$1'
    if ([version]$version -lt [version]'1.97') { throw 'Actualiza Rust con rustup update stable.' }
    $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
    if (-not (Test-Path -LiteralPath $vswhere)) { throw 'Faltan las herramientas de C++ de Visual Studio.' }
    $vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
    if (-not $vs) { throw 'Instala el componente de C++ para x64 de Visual Studio.' }

    # El código C del lector JPEG usa clang-cl. Tesseract se compila con el C++ de Visual Studio.
    $env:CC_x86_64_pc_windows_msvc = 'clang-cl'
    if (-not $toolchainPrevio) {
        $env:CMAKE_TOOLCHAIN_FILE = (Join-Path $PSScriptRoot 'herramientas\recrear-msvc.cmake').Replace('\', '/')
        if (-not $jpegPrevio) { $env:TURBOJPEG_SOURCE = 'vendor' }
    }
    Build-Recrear 'target' -ConLector
    if (-not $SinAvx2) {
        $env:RUSTFLAGS = '-Ctarget-cpu=x86-64-v3'
        Build-Recrear 'target-avx2'
    }
    if ($SoloCompilar) { return }

    New-Item -ItemType Directory -Force -Path 'entrega\herramientas' | Out-Null
    $ejecutables = @('entrega\Recrear.exe', 'entrega\LeerPagina.exe')
    Copy-Item -LiteralPath 'codigo\app\target\release\recrear-app.exe' -Destination 'entrega\Recrear.exe' -Force
    Copy-Item -LiteralPath 'codigo\app\target\release\examples\leer_detalle.exe' -Destination 'entrega\LeerPagina.exe' -Force
    Copy-Item -LiteralPath 'codigo\app\fuentes\LICENCIA-Inter.txt' -Destination 'entrega' -Force
    Copy-Item -LiteralPath 'codigo\app\comprobar\LICENCIA-OpenMoji.txt' -Destination 'entrega' -Force
    Copy-Item -LiteralPath 'docs\Inicio-rapido.txt' -Destination 'entrega\LEEME.txt' -Force
    New-Item -ItemType Directory -Force -Path 'entrega\Ejemplos' | Out-Null
    Copy-Item -LiteralPath 'docs\ejemplos\Rosa.png' -Destination 'entrega\Ejemplos\Rosa.png' -Force
    Copy-Item -LiteralPath 'codigo\app\comprobar\texto.png' -Destination 'entrega\Ejemplos\Texto.png' -Force
    $origenVariables = Join-Path $PSScriptRoot 'codigo\app\variables'
    $destinoVariables = Join-Path $PSScriptRoot 'entrega\variables'
    New-Item -ItemType Directory -Force -Path $destinoVariables | Out-Null
    $manifiesto = Join-Path $origenVariables 'manifest.json'
    $catalogoVariables = Get-Content -LiteralPath $manifiesto -Raw -Encoding UTF8 | ConvertFrom-Json
    foreach ($familia in $catalogoVariables.familias) {
        foreach ($recurso in @($familia.licencia) + $familia.archivos) {
            $origen = Join-Path $origenVariables $recurso.nombre
            if ((Get-FileHash -LiteralPath $origen -Algorithm SHA256).Hash -ne $recurso.sha256) {
                throw "El recurso tipográfico difiere del manifiesto. Revisa $origen."
            }
            Copy-Item -LiteralPath $origen -Destination $destinoVariables -Force
        }
    }
    Copy-Item -LiteralPath $manifiesto -Destination $destinoVariables -Force
    New-Item -ItemType Directory -Force -Path 'entrega\herramientas\taller' | Out-Null
    Copy-Item -LiteralPath 'herramientas\instalar_taller.ps1' -Destination 'entrega\herramientas' -Force
    Get-ChildItem -LiteralPath 'herramientas\taller' -File |
        Where-Object { $_.Extension -in '.py', '.ps1', '.txt', '.json' } |
        Copy-Item -Destination 'entrega\herramientas\taller' -Force
    if (-not $SinAvx2) {
        Copy-Item -LiteralPath 'codigo\app\target-avx2\release\recrear-app.exe' -Destination 'entrega\Recrear-avx2.exe' -Force
        $ejecutables += 'entrega\Recrear-avx2.exe'
    }
    foreach ($nombre in $binarios) {
        Copy-Item -LiteralPath "codigo\nucleo\target\release\$nombre.exe" -Destination 'entrega\herramientas' -Force
        if (-not $SinAvx2) {
            Copy-Item -LiteralPath "codigo\nucleo\target-avx2\release\$nombre.exe" -Destination "entrega\herramientas\$nombre-avx2.exe" -Force
        }
    }

    # Incluye las bibliotecas de Visual C++ que requieren los ejecutables portables.
    $crt = Get-ChildItem -Path "$vs\VC\Redist\MSVC\*\x64\Microsoft.VC*.CRT" -Directory |
        Sort-Object FullName | Select-Object -Last 1
    $bibliotecas = foreach ($exe in $ejecutables) {
        $informe = & llvm-readobj.exe --coff-imports $exe
        if ($LASTEXITCODE -ne 0) { throw "No se pudieron revisar las dependencias de $exe." }
        foreach ($linea in $informe) {
            if ($linea -match '^\s*Name: ((?:vcruntime|msvcp|concrt|vccorlib)\S*\.dll)\s*$') { $Matches[1] }
        }
    }
    $partes = $ejecutables + @('entrega\LICENCIA-Inter.txt', 'entrega\LICENCIA-OpenMoji.txt', 'entrega\fuentes', 'entrega\variables', 'entrega\tessdata', 'entrega\modelos', 'entrega\herramientas')
    $partes += @('entrega\LEEME.txt', 'entrega\Ejemplos')
    if ($MotorSolapes) {
        New-Item -ItemType Directory -Force -Path 'entrega\motor' | Out-Null
        Copy-Item -LiteralPath "$MotorSolapes\motor.exe", "$MotorSolapes\_internal" -Destination 'entrega\motor' -Recurse -Force
        $partes += 'entrega\motor'
    } else {
        Write-Warning 'El paquete se prepara sin Solapes. Para incluirlo, indica la carpeta con -MotorSolapes.'
    }
    if ($MotorOptico) {
        New-Item -ItemType Directory -Force -Path 'entrega\optico' | Out-Null
        Copy-Item -LiteralPath "$MotorOptico\optico.exe", "$MotorOptico\_internal" -Destination 'entrega\optico' -Recurse -Force
        Copy-Item -LiteralPath 'herramientas\fases\LEEME-OPTICO.txt' -Destination 'entrega' -Force
        $partes += @('entrega\optico', 'entrega\LEEME-OPTICO.txt')
    }
    foreach ($dll in ($bibliotecas | Sort-Object -Unique)) {
        if (-not $crt) { throw "Falta el redistribuible de Visual C++ para $dll." }
        Copy-Item -LiteralPath (Join-Path $crt.FullName $dll) -Destination 'entrega' -Force
        $partes += "entrega\$dll"
    }
    if (-not (Test-RecursosRecrear)) {
        & python.exe -B herramientas\preparar_texto.py entrega
        if ($LASTEXITCODE -ne 0 -or -not (Test-RecursosRecrear)) { throw 'No se pudieron preparar los datos del lector.' }
    }
    Compress-Archive -LiteralPath $partes -DestinationPath 'entrega\Recrear-portable.zip' -Force

    $nsis = @("${env:ProgramFiles(x86)}\NSIS\makensis.exe", "$env:ProgramFiles\NSIS\makensis.exe", (Get-Command makensis.exe -ErrorAction SilentlyContinue).Source) |
        Where-Object { $_ } |
        Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
    if ($nsis) {
        $opciones = @('/V2', "/DORIGEN=$PSScriptRoot\entrega", "/DSALIDA=$PSScriptRoot\entrega\Recrear-instalador.exe")
        if ($SinAvx2) { $opciones += '/DSIN_AVX2' }
        if (-not $MotorSolapes) { $opciones += '/DSIN_SOLAPES' }
        if ($MotorOptico) { $opciones += '/DCON_OPTICO' }
        & $nsis @opciones 'codigo\instalador\recrear.nsi'
        if ($LASTEXITCODE -ne 0) { throw 'Falló la creación del instalador de Recrear.' }
    } else {
        Write-Host 'El instalador es opcional y requiere NSIS. El ZIP portable está disponible.'
    }
    Write-Host "Recrear está listo en $PSScriptRoot\entrega."
} finally {
    $env:RUSTFLAGS = $opcionesPrevias
    $env:CC_x86_64_pc_windows_msvc = $compiladorPrevio
    $env:CMAKE_TOOLCHAIN_FILE = $toolchainPrevio
    $env:TURBOJPEG_SOURCE = $jpegPrevio
    $env:PATH = $pathPrevio
    Pop-Location
}
