# Instalar Recrear y probarlo en tu equipo

## 1. Descargar e instalar (sin compilar nada)

Cada vez que `main` pasa todas las pruebas en un Windows real, GitHub deja el instalador listo:

1. Entra en el repositorio en GitHub → **Releases** (columna de la derecha).
2. Abre el borrador **Recrear 0.5.0** (los borradores solo los ves tú, como dueño del repositorio).
3. Descarga **Recrear-instalador.exe** y ábrelo con doble clic.

El instalador pone el programa completo para tu usuario, sin permisos de administrador y sin instalar nada más:
el programa (versión para cualquier PC y versión AVX2, que elige solo), las 215 familias de fuentes libres, el lector
de texto con español e inglés, el segundo lector (PP-OCRv5) y las librerías de Visual C++. Queda en el menú Inicio
(«Recrear») y en «Aplicaciones instaladas», desde donde se desinstala.

El instalador todavía no va firmado (la firma de código necesita un certificado, que se compra): Windows SmartScreen
dirá «Windows protegió su PC». Pulsa **Más información → Ejecutar de todas formas**. Con un certificado, ese aviso
desaparece.

Si quieres que el borrador sea público (descarga sin entrar en GitHub), ábrelo y pulsa «Publish release».

## 2. Probarlo de verdad en tu PC, desde la ventana

Abre Recrear → menú **«•••»** → **«Comprobar este equipo»**. En uno o dos minutos enseña, prueba por prueba:

- que recrea PNG, JPG, WebP, TIFF, SVG y PDF con **0 píxeles distintos** (pintado por Recrear, como SVG y dibujado por
  otro programa);
- tu gráfica (AMD, Nvidia o Intel) frente al procesador: tiene que dar lo mismo;
- el texto: fuentes, idiomas y segundo lector cargados, una muestra con tildes leída exacta, la capa editable idéntica y
  un cambio de texto aplicado.

«Copiar informe» copia el resultado; también queda en `%LOCALAPPDATA%\Recrear\comprobacion.txt`.

Y con tus propios archivos: suelta una imagen o un PDF en la ventana → «Recrear» (debe decir «Idéntica al original:
0 píxeles distintos») → «Editar texto», cambia una caja y pulsa Intro → «Exportar». En «Editar texto» → «Lotes» puedes
hacer un documento por fila de un Excel, CSV o JSON escribiendo `{{columna}}` en las cajas que cambian.

Si algo falla, Recrear lo anota en `%LOCALAPPDATA%\Recrear\fallos.txt`: mándalo junto con el informe.

## 3. Para desarrolladores: compilarlo

No hace falta para usar Recrear. Si quieres compilarlo en tu PC (Windows 10/11 de 64 bits, unos 20 GB libres):

```powershell
winget install Rustlang.Rustup
winget install LLVM.LLVM
winget install NASM.NASM
winget install Kitware.CMake
winget install Python.Python.3.12
winget install Git.Git
winget install Microsoft.VisualStudio.2022.BuildTools --override "--quiet --wait --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install NSIS.NSIS
```

Las herramientas de C++ de Visual Studio tienen su propia licencia de Microsoft: al instalarlas la aceptas tú. Luego,
en una ventana nueva de PowerShell:

```powershell
git clone https://github.com/XaviDishScann/recrear-windows
cd recrear-windows
powershell -ExecutionPolicy Bypass -File .\compilar.ps1 -Pruebas
```

`compilar.ps1` comprueba los requisitos (no instala nada), compila, deja en `entrega\` el instalador y pasa las mismas
pruebas que GitHub (`-Gpu` también la de tu gráfica). La primera vez tarda de 20 a 40 minutos.
