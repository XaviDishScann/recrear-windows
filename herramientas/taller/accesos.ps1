$ErrorActionPreference = 'Stop'
$raiz = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\..')).Path
$interprete = (Resolve-Path -LiteralPath (Join-Path $raiz 'salida\venv\Scripts\python.exe')).Path
$relativa = & $interprete -X utf8 -E -s -B (Join-Path $PSScriptRoot 'rutas.py')
if ($LASTEXITCODE -ne 0 -or -not $relativa) { throw 'No se pudo localizar Recrear.' }
$carpeta = (Resolve-Path -LiteralPath (Join-Path $raiz $relativa)).Path
$programa = (Resolve-Path -LiteralPath (Join-Path $carpeta 'Recrear.exe')).Path
if (-not (Test-Path -LiteralPath (Join-Path $carpeta 'LeerPagina.exe') -PathType Leaf)) {
    throw 'Falta el lector de páginas de Recrear.'
}
$python = (Resolve-Path -LiteralPath (Join-Path $raiz 'salida\venv\Scripts\pythonw.exe')).Path
$conexion = New-Object -ComObject WScript.Shell
$ventanas = [ordered]@{
    'Taller local' = 'ventana.py'
    'Lectura de PDF' = 'lectura_pdf_ventana.py'
    'Páginas históricas' = 'historico_ventana.py'
    'Palabras impresas' = 'libros_selector.py'
}
foreach ($nombre in $ventanas.Keys) {
    $ventana = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot $ventanas[$nombre])).Path
    $ruta = Join-Path $carpeta ($nombre + '.lnk')
    $enlace = $conexion.CreateShortcut($ruta)
    if ((Test-Path -LiteralPath $ruta) -and $enlace.TargetPath -ne $python) {
        throw "Existe un acceso diferente con el nombre $nombre."
    }
    $enlace.TargetPath = $python
    $enlace.WorkingDirectory = $raiz
    $enlace.Arguments = '-X utf8 -E -s -B "' + $ventana + '"'
    $enlace.Description = "Recrear · $nombre"
    $enlace.IconLocation = $programa + ',0'
    $enlace.Save()
    $verificacion = $conexion.CreateShortcut($ruta)
    if ($verificacion.TargetPath -ne $python -or $verificacion.Arguments -ne $enlace.Arguments) {
        throw "Error al comprobar el acceso $nombre."
    }
    Write-Output $ruta
}
