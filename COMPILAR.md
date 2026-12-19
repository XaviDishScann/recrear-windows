# Recrear en tu equipo: usarlo, compilarlo y probarlo de verdad

## 1. Usarlo ya (sin compilar)

Cada push compila y prueba todo en un Windows real de GitHub. En la pestaña **Actions** del repositorio, abre la última
ejecución verde de «Windows» y descarga el archivo **recrear-windows**. Dentro, en `entrega/`:

- `Recrear-instalador.exe`: se instala para tu usuario, sin permisos de administrador (menú Inicio y «Aplicaciones
  instaladas»; se desinstala desde ahí).
- `Recrear-portable.zip`: descomprímelo en cualquier carpeta y abre `Recrear.exe`.

El instalador no va firmado (eso necesita un certificado de firma de código, que se compra): Windows SmartScreen dirá
«Windows protegió su PC». Pulsa «Más información» → «Ejecutar de todas formas». Firmarlo quita el aviso.

## 2. Compilarlo en tu PC

Requisitos (una vez; Windows 10 1903 o posterior, o Windows 11, de 64 bits; unos 20 GB libres):

```powershell
winget install Rustlang.Rustup
winget install LLVM.LLVM
winget install NASM.NASM
winget install Kitware.CMake
winget install Python.Python.3.12
winget install Git.Git
winget install Microsoft.VisualStudio.2022.BuildTools --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install NSIS.NSIS        # opcional: solo para hacer el instalador
```

Las herramientas de C++ de Visual Studio tienen su propia licencia de Microsoft: al instalarlas la aceptas tú.
Después de instalar, abre una ventana nueva de PowerShell y:

```powershell
git clone https://github.com/XaviDishScann/recrear-windows
cd recrear-windows
powershell -ExecutionPolicy Bypass -File .\compilar.ps1
```

`compilar.ps1` comprueba que todo esté (y si falta algo te dice qué instalar; él no instala nada), compila el núcleo y
la app en sus dos versiones (cualquier PC y AVX2), baja las fuentes libres, los idiomas del lector y el segundo lector
(con su huella SHA-256 comprobada) y deja en `entrega\` el programa, el portable y, con NSIS, el instalador.
La primera vez tarda de 20 a 40 minutos y necesita internet; las siguientes, mucho menos.

## 3. Probarlo de verdad en tu PC

```powershell
powershell -ExecutionPolicy Bypass -File .\compilar.ps1 -Pruebas
```

Pasa las mismas pruebas que GitHub: robustez con 1.600 archivos dañados, calidad frente a la línea base, recreación
1:1 pintada por la app y por resvg (los dos motores y todos los formatos), la ventana de verdad, y la edición de texto
con lotes (con los datos en una carpeta con «ñ» y tildes). Al final enseña un resumen OK / FALLO; los detalles quedan
en `salida\`.

- `-Gpu`: también la GPU de tu equipo (AMD, Nvidia o Intel): comprueba que da lo mismo que la CPU. Es la prueba que
  falta de la fase 9, porque en GitHub no hay gráfica de verdad.
- `-Estudio`: también la coherencia del Estudio (tarda: vuelve a compilar el texto).
- `-PruebaInstalador`: instala y desinstala en silencio una copia de prueba. Usa los mismos nombres que la instalación
  de verdad: si ya tienes Recrear instalado, después tendrás que reinstalarlo.

Prueba a mano: abre `entrega\Recrear.exe`, suelta una imagen o un PDF, pulsa «Recrear» (debe decir «Idéntica al
original: 0 píxeles distintos»), luego «Editar texto», cambia una caja y pulsa Intro, y «Exportar». En el menú «•••»
verás si las comparaciones van en tu gráfica.

## 4. Si algo falla

- Un fallo interno de la app queda anotado en `%LOCALAPPDATA%\Recrear\fallos.txt` (fecha, versión y mensaje): mándalo.
- `compilar.ps1` sale con el número de pruebas que fallaron; el registro completo de cada una está en `salida\`.
