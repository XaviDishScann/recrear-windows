# Prueba los archivos finales después de extraer el ZIP o ejecutar el instalador.
param(
    [Parameter(Mandatory)][string]$Carpeta,
    [Parameter(Mandatory)][string]$Salida
)
$ErrorActionPreference = 'Stop'
$Carpeta = (Resolve-Path -LiteralPath $Carpeta).Path
$Salida = (New-Item -ItemType Directory -Path $Salida).FullName
$entrada = "$Carpeta\Ejemplos\Texto.png"
foreach ($archivo in @('Recrear.exe', 'LeerPagina.exe', 'Ejemplos\Rosa.png', 'Ejemplos\Texto.png',
                       'motor\motor.exe', 'motor\_internal\bin\jerarquia.exe', 'motor\_internal\bin\nucleos.exe',
                       'motor\_internal\bin\oclusiones.exe', 'optico\optico.exe', 'optico\_internal\_tkinter.pyd',
                       'optico\_internal\_tcl_data\init.tcl', 'optico\_internal\_tk_data\tk.tcl', 'modelos\det.onnx', 'modelos\latin_rec.onnx',
                       'tessdata\eng.traineddata', 'tessdata\spa.traineddata', 'variables\manifest.json')) {
    if ((Get-Item -LiteralPath "$Carpeta\$archivo").Length -eq 0) { throw "Archivo vacío en el paquete ($archivo)." }
}

function Invoke-PruebaRecrear([string]$Programa, [string[]]$Opciones) {
    $argumentos = ($Opciones | ForEach-Object { '"' + $_ + '"' }) -join ' '
    $p = Start-Process -FilePath "$Carpeta\$Programa" -ArgumentList $argumentos -WorkingDirectory $Carpeta -WindowStyle Hidden -PassThru
    if (-not $p.WaitForExit(180000)) {
        $p.Kill($true)
        throw "Tiempo de espera agotado en $Programa."
    }
    if ($p.ExitCode -ne 0) { throw "Falló $Programa con código $($p.ExitCode)." }
}

$entorno = $env:Path, $env:PYTHONHOME, $env:PYTHONPATH, $env:RECREAR_SIN_RED, $env:RECREAR_RECUPERACION
try {
    # Aislar los auxiliares de Python y de las bibliotecas del compilador.
    $env:Path = "$env:SystemRoot\System32;$env:SystemRoot"
    $env:PYTHONHOME = $env:PYTHONPATH = $null
    $env:RECREAR_SIN_RED = '1'
    $env:RECREAR_RECUPERACION = "$Salida\recuperacion"
    Invoke-PruebaRecrear 'Recrear.exe' @('--probar-ornamento', "$Carpeta\Ejemplos\Rosa.png", "$Salida\proyecto")
    $control = Get-Content -LiteralPath "$Salida\proyecto\control.json" -Raw | ConvertFrom-Json
    if (-not ($control.ok -and $control.atajos_verificados -and $control.deshacer_verificado -and
        $control.rehacer_verificado -and $control.diferencias_al_reabrir -eq 0)) {
        throw 'El proyecto de prueba no superó la comprobación de edición y reapertura.'
    }
    foreach ($motor in 'motor', 'optico') {
        $png = "$Salida\$motor.png"
        Invoke-PruebaRecrear "$motor\$motor.exe" @($entrada, $png)
        $datos = [IO.File]::ReadAllBytes($png)
        if ($datos.Length -lt 33 -or [BitConverter]::ToString($datos, 0, 8) -ne '89-50-4E-47-0D-0A-1A-0A' -or
            [BitConverter]::ToString($datos, 16, 8) -ne [BitConverter]::ToString([IO.File]::ReadAllBytes($entrada), 16, 8) -or
            $datos[24] -ne 16) { throw "Salida PNG de 16 bits inválida en $motor." }
    }
    Write-Host "Pruebas de edición, reapertura y ambos motores superadas en $Carpeta."
} finally {
    $env:Path, $env:PYTHONHOME, $env:PYTHONPATH, $env:RECREAR_SIN_RED, $env:RECREAR_RECUPERACION = $entorno
}
