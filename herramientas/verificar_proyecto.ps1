# Abre, guarda y vuelve a abrir un proyecto real de Estudio en procesos separados.
# La prueba deja todos sus resultados en una carpeta nueva bajo salida.
param(
    [Parameter(Mandatory=$true)][string]$Programa,
    [Parameter(Mandatory=$true)][string]$Proyecto,
    [string]$Referencia
)
$ErrorActionPreference='Stop'
$exe=(Resolve-Path -LiteralPath $Programa).Path
$ruta=(Resolve-Path -LiteralPath $Proyecto).Path
if ([IO.Path]::GetExtension($ruta) -ne '.recrear'){throw 'Elige un proyecto de Estudio con extensión .recrear.'}
$fuente=(Get-FileHash -LiteralPath $ruta).Hash
$base=Join-Path (Split-Path $PSScriptRoot -Parent) ('salida\reapertura-'+[Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $base | Out-Null
$estadoRed=$env:RECREAR_SIN_RED
$recuperacion=$env:RECREAR_RECUPERACION
try {
    $env:RECREAR_SIN_RED='1'
    $env:RECREAR_RECUPERACION=Join-Path $base 'recuperacion'
    $entrada=$ruta
    $previo=@{}
    foreach($paso in 1,2){
        $directorio=Join-Path $base "sesion-$paso"
        $opciones='--autoprueba "'+$entrada+'" "'+$directorio+'" --segundo-plano'
        $proceso=Start-Process -FilePath $exe -ArgumentList $opciones -WorkingDirectory (Split-Path -Parent $exe) -WindowStyle Hidden -PassThru
        if(!$proceso.WaitForExit(180000)){throw "El proceso $($proceso.Id) sigue abierto después de tres minutos."}
        $resultado=Get-Content -LiteralPath (Join-Path $directorio 'informe.json') -Raw -Encoding utf8 | ConvertFrom-Json
        if($proceso.ExitCode -ne 0 -or $resultado.error){throw "Falló Recrear. $($resultado.error)"}
        $entrada=Join-Path $directorio 'reabierto.recrear'
        if(!(Test-Path -LiteralPath $entrada -PathType Leaf)){throw 'Falta el proyecto guardado.'}
        foreach($archivo in 'escena.rgba','escena.svg'){
            $hash=(Get-FileHash -LiteralPath (Join-Path $directorio $archivo)).Hash
            if($Referencia){
                $testigo=if($archivo -eq 'escena.rgba'){'edicion.rgba'}else{'texto.svg'}
                if($hash -ne (Get-FileHash -LiteralPath (Join-Path $Referencia $testigo)).Hash){throw "No coincide $archivo con el testigo."}
            }
            if($paso -eq 2 -and $previo[$archivo] -ne $hash){throw "Cambió $archivo en la segunda apertura."}
            $previo[$archivo]=$hash
            [pscustomobject]@{Proceso=$proceso.Id; Vuelta=$paso; Archivo=$archivo; SHA256=$hash}
        }
    }
    if((Get-FileHash -LiteralPath $ruta).Hash -ne $fuente){throw 'Cambió el proyecto de entrada.'}
    "Reapertura verificada. Resultados en $base"
} finally {
    $env:RECREAR_SIN_RED=$estadoRed
    $env:RECREAR_RECUPERACION=$recuperacion
}
