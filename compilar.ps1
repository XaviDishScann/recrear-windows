<#
.SYNOPSIS
  Compila Recrear en tu Windows, deja la carpeta entrega\ lista para usar y, si quieres, pasa las mismas pruebas reales
  que GitHub Actions. Ver COMPILAR.md.

.EXAMPLE
  .\compilar.ps1                    # compila y prepara entrega\ (Recrear.exe, portable y, con NSIS, el instalador)
  .\compilar.ps1 -Pruebas           # además, las pruebas reales (calidad, 1:1, robustez, ventana, texto y lotes)
  .\compilar.ps1 -Pruebas -Gpu      # y la de la GPU (la tarjeta AMD, Nvidia o Intel de este equipo)
  .\compilar.ps1 -Pruebas -Estudio  # y la del Estudio (compila otra vez el texto: tarda)

.NOTES
  -PruebaInstalador instala el instalador en silencio en %LOCALAPPDATA%\Programs\RecrearPrueba y lo desinstala.
  Usa los mismos nombres que la instalación de verdad (acceso «Recrear» del menú Inicio y su entrada en «Aplicaciones
  instaladas»): si ya tienes Recrear instalado, al terminar esa prueba tendrás que volver a instalarlo. Por eso va aparte.
  El script no instala nada en el sistema: si falta algo, dice qué es y cómo instalarlo.
#>
param([switch]$Pruebas, [switch]$Gpu, [switch]$Estudio, [switch]$PruebaInstalador, [switch]$SinAvx2)
$ErrorActionPreference = "Stop"
$raiz = $PSScriptRoot
Set-Location $raiz
$t0 = Get-Date
$resumen = [System.Collections.Generic.List[string]]::new()
$fallos = 0

function Paso([string]$t) { Write-Host ""; Write-Host "== $t" -ForegroundColor Cyan }
function Anotar([string]$que, [bool]$ok) {
  $script:resumen.Add(("{0} {1}" -f $(if ($ok) { "OK   " } else { "FALLO" }), $que))
  if (-not $ok) { $script:fallos++ }
}
# cargo en una carpeta; devuelve si salió bien (no corta: las pruebas siguen aunque una falle)
# (no puede llamarse «Cargo»: PowerShell no distingue mayúsculas y la función se llamaría a sí misma en vez de a cargo.exe)
function EnCarpeta([string]$dir, [string[]]$a) {
  Push-Location (Join-Path $raiz $dir)
  # la salida de cargo va a la pantalla (Out-Host), no al valor que devuelve la función
  try { & cargo.exe @a | Out-Host; return ($LASTEXITCODE -eq 0) } finally { Pop-Location }
}
function Obligatorio([bool]$ok, [string]$que) { if (-not $ok) { Write-Host "No pude $que. Mira el error de arriba." -ForegroundColor Red; exit 1 } }

# ------------------------------------------------------------------ 1. lo necesario
Paso "Comprobando lo necesario"
$faltan = 0
function Falta([string]$que, [string]$como) { Write-Host ("FALTA {0}. Instálalo con:`n    {1}" -f $que, $como) -ForegroundColor Yellow; $script:faltan++ }
foreach ($d in "C:\Program Files\LLVM\bin", "C:\Program Files\NASM", "$env:USERPROFILE\.cargo\bin") { if ((Test-Path $d) -and ($env:PATH -notlike "*$d*")) { $env:PATH = "$d;$env:PATH" } }
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { Falta "Rust" "winget install Rustlang.Rustup   (luego abre otra ventana de PowerShell)" }
else {
  $v = ((rustc --version) -replace '^rustc (\d+\.\d+).*$', '$1')
  if ([version]$v -lt [version]"1.97") { Falta "Rust 1.97 o posterior (tienes $v)" "rustup update stable" }
}
if (-not (Get-Command clang-cl -ErrorAction SilentlyContinue)) { Falta "LLVM (clang-cl, compila el lector JPEG)" "winget install LLVM.LLVM" }
if (-not (Get-Command nasm -ErrorAction SilentlyContinue)) { Falta "NASM (libjpeg-turbo)" "winget install NASM.NASM" }
if (-not (Get-Command cmake -ErrorAction SilentlyContinue)) { Falta "CMake (compila Tesseract)" "winget install Kitware.CMake" }
# el «python» de la Microsoft Store es un atajo que no ejecuta nada: se comprueba que responda de verdad
$py = if (Get-Command python -ErrorAction SilentlyContinue) { (& python --version 2>&1 | Out-String).Trim() } else { "" }
if ($py -notmatch '^Python 3\.') { Falta "Python 3 (prepara fuentes, idiomas y modelos; pruebas)" "winget install Python.Python.3.12" }
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$vs = if (Test-Path $vswhere) { & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath } else { $null }
if (-not $vs) { Falta "las herramientas de C++ de Visual Studio (enlazador y compilador de Tesseract)" 'winget install Microsoft.VisualStudio.2022.BuildTools --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"' }
$nsis = @("${env:ProgramFiles(x86)}\NSIS\makensis.exe", "$env:ProgramFiles\NSIS\makensis.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $nsis) { Write-Host "Sin NSIS: no se hará el instalador (opcional: winget install NSIS.NSIS). El portable sí." }
$libre = (Get-PSDrive -Name ((Get-Item $raiz).PSDrive.Name)).Free / 1GB
if ($libre -lt 20) { Write-Host ("Aviso: quedan {0:N0} GB libres; la compilación completa necesita unos 20 GB." -f $libre) -ForegroundColor Yellow }
if ($faltan) { Write-Host "`nInstala lo que falta y vuelve a ejecutar .\compilar.ps1" -ForegroundColor Yellow; exit 1 }
Write-Host ("Todo listo: {0}, {1}" -f (rustc --version), $(if ($vs) { "Visual Studio en $vs" } else { "" }))
# el C (lector JPEG y libjpeg-turbo) con clang-cl, como en GitHub; el C++ de Tesseract, con el de Visual Studio
$env:CC_x86_64_pc_windows_msvc = "clang-cl"

# ------------------------------------------------------------------ 2. compilar
Paso "Compilando el núcleo y la app (la primera vez: 20 a 40 minutos y conexión a internet)"
Obligatorio (EnCarpeta "codigo\nucleo" @("build", "--release", "--locked", "--bin", "recrear", "--bin", "recrear_pm", "--bin", "recrear_zip", "--bin", "sonda_escena")) "compilar el núcleo"
Obligatorio (EnCarpeta "codigo\app" @("build", "--release", "--locked")) "compilar la app"
if (-not $SinAvx2) {
  Paso "Compilando la versión AVX2 (CPU desde 2013-2015; misma salida, más rápida)"
  $env:RUSTFLAGS = "-Ctarget-cpu=x86-64-v3"; $env:CARGO_TARGET_DIR = "target-avx2"
  try {
    Obligatorio (EnCarpeta "codigo\nucleo" @("build", "--release", "--locked", "--bin", "recrear", "--bin", "recrear_pm", "--bin", "recrear_zip")) "compilar el núcleo AVX2"
    Obligatorio (EnCarpeta "codigo\app" @("build", "--release", "--locked")) "compilar la app AVX2"
  } finally { Remove-Item Env:RUSTFLAGS; Remove-Item Env:CARGO_TARGET_DIR }
  foreach ($b in "recrear", "recrear_pm", "recrear_zip") { Copy-Item "codigo\nucleo\target-avx2\release\$b.exe" "codigo\nucleo\target\release\$b-avx2.exe" -Force }
}

# ------------------------------------------------------------------ 3. entrega\
Paso "Preparando entrega\ (programa, fuentes libres, idiomas del lector y segundo lector)"
New-Item -ItemType Directory -Force entrega, entrega\herramientas | Out-Null
Copy-Item codigo\app\target\release\recrear-app.exe entrega\Recrear.exe -Force
if (-not $SinAvx2) { Copy-Item codigo\app\target-avx2\release\recrear-app.exe entrega\Recrear-avx2.exe -Force }
Copy-Item codigo\app\fuentes\LICENCIA-Inter.txt entrega\ -Force
# las librerías de Visual C++ que importan los .exe, junto al programa (para que abra en un Windows sin ellas)
$crt = Get-ChildItem "$vs\VC\Redist\MSVC\*\x64\Microsoft.VC*.CRT" -Directory -ErrorAction SilentlyContinue | Sort-Object FullName | Select-Object -Last 1
$importa = @(foreach ($e in "entrega\Recrear.exe", "entrega\Recrear-avx2.exe") { if (Test-Path $e) { & llvm-readobj --coff-imports $e | Select-String -Pattern '^\s*Name: (\S+\.dll)\s*$' | ForEach-Object { $_.Matches[0].Groups[1].Value.ToLower() } } }) | Sort-Object -Unique
foreach ($d in @($importa | Where-Object { $_ -match '^(vcruntime|msvcp|concrt|vccorlib)' })) {
  if ($crt -and (Test-Path (Join-Path $crt.FullName $d))) { Copy-Item (Join-Path $crt.FullName $d) entrega\ -Force } else { Write-Host "Aviso: no encontré $d para llevarla junto al programa" -ForegroundColor Yellow }
}
$hayDatos = (Test-Path entrega\tessdata\spa.traineddata) -and (Test-Path entrega\modelos\latin_rec.onnx) -and (Test-Path entrega\modelos\det.onnx) -and (Test-Path entrega\modelos\migan.onnx) -and ((Get-ChildItem entrega\fuentes -Directory -ErrorAction SilentlyContinue).Count -ge 200)
if (-not $hayDatos) { python prueba\preparar_texto.py entrega; Obligatorio ($LASTEXITCODE -eq 0) "bajar las fuentes, los idiomas o el modelo" }
else { Write-Host "Fuentes, idiomas y modelos ya están en entrega\ (bórralos para bajarlos de nuevo)." }
foreach ($b in "recrear", "recrear_pm", "recrear_zip", "recrear-avx2", "recrear_pm-avx2", "recrear_zip-avx2") {
  if (Test-Path "codigo\nucleo\target\release\$b.exe") { Copy-Item "codigo\nucleo\target\release\$b.exe" entrega\herramientas\ -Force }
}
$partes = @("entrega\Recrear.exe", "entrega\LICENCIA-Inter.txt", "entrega\fuentes", "entrega\tessdata", "entrega\modelos") + @(Get-ChildItem entrega\*.dll | ForEach-Object { $_.FullName })
if (Test-Path entrega\Recrear-avx2.exe) { $partes += "entrega\Recrear-avx2.exe" }
Compress-Archive -Force -Path $partes -DestinationPath entrega\Recrear-portable.zip
Anotar "portable: entrega\Recrear-portable.zip" (Test-Path entrega\Recrear-portable.zip)
if ($nsis) {
  & $nsis -V2 "-DORIGEN=$raiz\entrega" "-DSALIDA=$raiz\entrega\Recrear-instalador.exe" codigo\instalador\recrear.nsi | Out-Host
  Anotar "instalador: entrega\Recrear-instalador.exe" ($LASTEXITCODE -eq 0)
}

# ------------------------------------------------------------------ 4. pruebas reales
if ($Pruebas) {
  New-Item -ItemType Directory -Force salida | Out-Null
  Paso "Pruebas unitarias de la app y robustez (archivos dañados a propósito)"
  Anotar "pruebas unitarias de la app" (EnCarpeta "codigo\app" @("test", "--release", "--locked", "--lib"))
  Anotar "integridad de los pixeles RGBA" (EnCarpeta "codigo\app" @("test", "--release", "--locked", "--bin", "prueba_1a1"))
  Anotar "planificacion y curvas del afinado" (EnCarpeta "codigo\nucleo" @("test", "--release", "--locked", "--lib", "--", "precision::"))
  python -m unittest discover -s prueba -p test_integridad.py; Anotar "controles negativos del evaluador" ($LASTEXITCODE -eq 0)
  Anotar "robustez: 1.600 PNG, JPG y TIFF dañados" (EnCarpeta "codigo\app" @("test", "--release", "--locked", "--test", "archivos_rotos", "--", "--nocapture"))
  Paso "Calidad (determinismo AVX2/básica y línea base propia)"
  python prueba\windows.py codigo\nucleo\target\release salida; Anotar "calidad (prueba\windows.py)" ($LASTEXITCODE -eq 0)
  Paso "Recreación 1:1 pintada por la app y por resvg (dos motores y todos los formatos)"
  python prueba\fase3.py codigo\nucleo\target\release codigo\app\target\release salida\fase3; Anotar "1:1 (prueba\fase3.py)" ($LASTEXITCODE -eq 0)
  Paso "La ventana de verdad (soltar, recrear, comparar y exportar)"
  $env:RECREAR_PRUEBA_IMG = "$raiz\prueba\imagenes\openmoji_castillo.png"; $env:RECREAR_PRUEBA_SALIDA = "$raiz\salida\ventana"; $env:RECREAR_PRUEBA_TEMA = "claro"
  Anotar "ventana" (EnCarpeta "codigo\app" @("test", "--release", "--locked", "--test", "ventana", "--", "--nocapture"))
  Paso "Edición de texto y lotes en la ventana (datos en una carpeta con «ñ» y tildes)"
  $d = "$raiz\salida\datos-ñandú-José"
  New-Item -ItemType Directory -Force $d | Out-Null
  Copy-Item -Recurse -Force entrega\fuentes, entrega\tessdata, entrega\modelos $d
  $env:RECREAR_PRUEBA_TEXTO_IMG = "$raiz\prueba\fase4\factura_0_003.png"; $env:RECREAR_PRUEBA_SALIDA = "$raiz\salida\texto"
  $env:RECREAR_FUENTES = "$d\fuentes"; $env:RECREAR_TESSDATA = "$d\tessdata"; $env:RECREAR_MODELOS = "$d\modelos"
  Anotar "texto: factura 2025→2026, SVG editable y lote de 3 documentos" (EnCarpeta "codigo\app" @("test", "--release", "--locked", "--test", "texto", "--", "--nocapture"))
  if ($Estudio) {
    Paso "Estudio (coherencia en las 14 imágenes)"
    Anotar "Estudio" (EnCarpeta "codigo\estudio" @("test", "--release", "--locked", "--", "--nocapture", "--test-threads", "1"))
  }
  if ($Gpu) {
    Paso "GPU de este equipo (comparaciones idénticas a la CPU)"
    Obligatorio (EnCarpeta "codigo\gpu" @("build", "--release", "--locked", "--bin", "gpu_info", "--bin", "recrear_pm_gpu", "--bin", "comprobar_exacta")) "compilar la parte de la GPU"
    & "codigo\gpu\target\release\gpu_info.exe" | Out-Host
    Anotar "GPU = CPU con datos al azar" (EnCarpeta "codigo\gpu" @("test", "--release", "--locked", "--", "--nocapture"))
    python prueba\gpu.py codigo\gpu\target\release salida\gpu; Anotar "GPU: precisión máxima igual que en la CPU" ($LASTEXITCODE -eq 0)
  }
  if ($PruebaInstalador -and $nsis) {
    Paso "Instalador y portable de verdad (instala y desinstala una copia de prueba)"
    & .\prueba\arranque.ps1 -Entrega "$raiz\entrega" -Salida "$raiz\salida\arranque"; Anotar "instalador y portable (prueba\arranque.ps1)" ($LASTEXITCODE -eq 0)
  }
}

# ------------------------------------------------------------------ 5. resumen
Paso ("Hecho en {0:N0} minutos" -f ((Get-Date) - $t0).TotalMinutes)
foreach ($l in $resumen) { Write-Host $l -ForegroundColor $(if ($l.StartsWith("OK")) { "Green" } else { "Red" }) }
Write-Host "`nEl programa está en entrega\Recrear.exe (ábrelo con doble clic). Resultados de las pruebas en salida\."
exit $fallos
