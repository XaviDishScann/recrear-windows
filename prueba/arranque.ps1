# Prueba real de la fase 3 en Windows: el .exe portable y el instalador arrancan la ventana de verdad, recrean,
# exportan SVG, PNG y .zip con 0 píxeles distintos y se cierran solos; el instalador instala sin administrador,
# crea el acceso del menú Inicio y la entrada de «Aplicaciones instaladas», y el desinstalador lo quita todo.
param([string]$Entrega, [string]$Salida)
$ErrorActionPreference = "Stop"
$raiz = Split-Path -Parent $PSScriptRoot
$imagenes = @("$raiz\prueba\imagenes\openmoji_castillo.png", "$raiz\prueba\fase3\punto_1x1.png", "$raiz\prueba\fase3\castillo_foto.jpg", "$raiz\prueba\imagenes\skimage_texto_escaneado.png",
  "$raiz\prueba\formatos\documento.pdf", "$raiz\prueba\formatos\castillo.webp", "$raiz\prueba\formatos\dibujo.svg")
$mal = 0
New-Item -ItemType Directory -Force $Salida | Out-Null

function Autoprueba([string]$exe, [string]$img, [string]$dir, [string]$que, [switch]$Comprobar) {
  New-Item -ItemType Directory -Force $dir | Out-Null
  $t = Get-Date
  $extra = if ($Comprobar) { " --comprobar" } else { "" }
  $p = Start-Process -FilePath $exe -ArgumentList "--autoprueba `"$img`" `"$dir`"$extra" -Wait -PassThru -RedirectStandardOutput (Join-Path $dir "stdout.txt") -RedirectStandardError (Join-Path $dir "stderr.txt")
  $s = [math]::Round(((Get-Date) - $t).TotalSeconds, 1)
  $inf = Join-Path $dir "informe.json"
  if (-not (Test-Path $inf)) {
    Write-Host ("FALLO {0} {1}: sin informe (salida {2}, 0x{3:X8})" -f $que, (Split-Path -Leaf $img), $p.ExitCode, $p.ExitCode)
    foreach ($f in Get-ChildItem $dir) { Write-Host "  --- $($f.Name)"; Get-Content $f.FullName -TotalCount 40 -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "  $_" } }
    return $false }
  $j = Get-Content $inf -Raw | ConvertFrom-Json
  $ok = $j.ok -and $p.ExitCode -eq 0 -and (Test-Path (Join-Path $dir "ventana.png"))
  Write-Host ("{0} {1} {2}: salida {3}, motor {4}, distintos {5}/{6}/{7}, {8} s, GPU {9} {10}" -f ($(if ($ok) {"OK   "} else {"FALLO"})), $que, (Split-Path -Leaf $img), $p.ExitCode, $j.motor, $j.distintos, $j.quedan, $j.quedan_svg, $s, $j.gpu, $j.error)
  if ($Comprobar) { Write-Host ("  «Comprobar este equipo»: {0}" -f $j.comprobacion_ok); if ($j.comprobacion) { $j.comprobacion -split "`n" | ForEach-Object { Write-Host "    $_" } } }
  return $ok
}

# 0. El manifiesto de Windows va dentro de los dos .exe (página de códigos UTF-8: rutas con «ñ» o tildes; sin elevación)
foreach ($n in "Recrear.exe", "Recrear-avx2.exe") {
  $b = [System.IO.File]::ReadAllBytes((Join-Path $Entrega $n))
  $t = [System.Text.Encoding]::ASCII.GetString($b)
  # el enlazador puede reescribir el XML (prefijos, espacios): se buscan las piezas, no la línea exacta
  $ok = ($t -match 'activeCodePage[^>]*>\s*UTF-8\s*<') -and $t.Contains("asInvoker")
  Write-Host ("{0} manifiesto de {1}: UTF-8 y asInvoker {2}" -f ($(if ($ok) {"OK   "} else {"FALLO"})), $n, $ok)
  if (-not $ok) { $mal++ }
}

# 1. El .exe portable: se descomprime en una carpeta cualquiera y se abre tal cual
$port = Join-Path $Salida "portable"
Expand-Archive -Force (Join-Path $Entrega "Recrear-portable.zip") (Join-Path $port "programa")
foreach ($img in $imagenes) {
  if (-not (Autoprueba (Join-Path $port "programa\Recrear.exe") $img (Join-Path $port (Split-Path -LeafBase $img)) "portable")) { $mal++ }
}
# «Comprobar este equipo» en el programa descomprimido (con sus fuentes, idiomas y modelos al lado)
if (-not (Autoprueba (Join-Path $port "programa\Recrear.exe") $imagenes[0] (Join-Path $port "comprobar") "portable (comprobar este equipo)" -Comprobar)) { $mal++ }
# la versión normal (sin AVX2), forzada, da lo mismo
$env:RECREAR_CPU_BASICA = "1"
if (-not (Autoprueba (Join-Path $port "programa\Recrear.exe") $imagenes[0] (Join-Path $port "castillo-cpu-basica") "portable (cpu básica)")) { $mal++ }
Remove-Item Env:RECREAR_CPU_BASICA

# 2. El instalador, en silencio y sin administrador
$dest = Join-Path $env:LOCALAPPDATA "Programs\RecrearPrueba"
$p = Start-Process -FilePath (Join-Path $Entrega "Recrear-instalador.exe") -ArgumentList "/S /D=$dest" -Wait -PassThru
$lnk = Join-Path ([Environment]::GetFolderPath("Programs")) "Recrear.lnk"
$reg = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Recrear"
$texto = (Test-Path "$dest\tessdata\eng.traineddata") -and (Test-Path "$dest\tessdata\spa.traineddata") -and ((Get-ChildItem "$dest\fuentes" -Directory -ErrorAction SilentlyContinue).Count -ge 200) -and (Test-Path "$dest\modelos\latin_rec.onnx") -and (Test-Path "$dest\modelos\det.onnx") -and (Test-Path "$dest\modelos\migan.onnx") -and (Test-Path "$dest\vcruntime140.dll")
Write-Host ("{0} instalador: fuentes, idiomas, segundo lector y Visual C++ junto al programa {1}" -f ($(if ($texto) {"OK   "} else {"FALLO"})), $texto)
$inst = ($p.ExitCode -eq 0) -and (Test-Path "$dest\Recrear.exe") -and (Test-Path $lnk) -and (Test-Path $reg) -and $texto
Write-Host ("{0} instalador: salida {1}, programa {2}, acceso en Inicio {3}, en Aplicaciones instaladas {4}" -f ($(if ($inst) {"OK   "} else {"FALLO"})), $p.ExitCode, (Test-Path "$dest\Recrear.exe"), (Test-Path $lnk), (Test-Path $reg))
if (-not $inst) { $mal++ }
foreach ($img in $imagenes[0..1]) {
  if (-not (Autoprueba "$dest\Recrear.exe" $img (Join-Path $Salida ("instalado-" + (Split-Path -LeafBase $img))) "instalado")) { $mal++ }
}
if (-not (Autoprueba "$dest\Recrear.exe" $imagenes[0] (Join-Path $Salida "instalado-comprobar") "instalado (comprobar este equipo)" -Comprobar)) { $mal++ }
# 3. El desinstalador lo quita todo
$p = Start-Process -FilePath "$dest\Desinstalar Recrear.exe" -ArgumentList "/S _?=$dest" -Wait -PassThru
$fuera = ($p.ExitCode -eq 0) -and -not (Test-Path "$dest\Recrear.exe") -and -not (Test-Path $lnk) -and -not (Test-Path $reg) -and -not (Test-Path "$dest\fuentes") -and -not (Test-Path "$dest\tessdata") -and -not (Test-Path "$dest\modelos") -and -not (Test-Path "$dest\vcruntime140.dll")
Write-Host ("{0} desinstalador: salida {1}, quedan programa {2}, acceso {3}, registro {4}" -f ($(if ($fuera) {"OK   "} else {"FALLO"})), $p.ExitCode, (Test-Path "$dest\Recrear.exe"), (Test-Path $lnk), (Test-Path $reg))
if (-not $fuera) { $mal++ }
Write-Host "Fallos: $mal"
exit $mal
