# Compilar Recrear en Windows x64

Usa PowerShell 7 en la raíz del repositorio. Instala Rust estable 1.97 o superior con el destino MSVC x64, las herramientas de C++ de Visual Studio 2022 o posterior con Windows SDK, CMake, LLVM con clang-cl y llvm-readobj, NASM y Python 3.12 x64. Para generar el instalador necesitas también NSIS 3.

```powershell
.\compilar.ps1
```

La primera compilación necesita acceso a Internet para obtener dependencias, fuentes, idiomas y modelos. El script crea la aplicación, las utilidades de consola y el archivo portable en `entrega`. Si encuentra makensis.exe también crea `Recrear-instalador.exe`. El Taller se prepara por separado, como indica el [manual de uso](README.md).

- `-SinAvx2` omite los ejecutables optimizados para x86-64-v3.
- `-SoloCompilar` omite la descarga de recursos y el empaquetado.
- `-Pruebas` ejecuta las pruebas unitarias integradas en el núcleo y la aplicación.

Para comprobar la compilación base y las pruebas unitarias, ejecuta `.\compilar.ps1 -SoloCompilar -SinAvx2 -Pruebas`.

## Publicar una candidata

Actualiza de forma coherente la versión en `codigo/app/Cargo.toml`, su archivo Cargo.lock y `codigo/instalador/recrear.nsi`. La ejecución manual de Windows en GitHub Actions genera los paquetes para revisión. Para publicar una candidata desde main, incluye en el mensaje del commit la marca `[publicar v0.6.0-rc.2]` con la versión correspondiente. El flujo comprueba las sumas SHA-256 y conserva las etiquetas y versiones existentes.
