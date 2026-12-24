# Compilar Recrear para Windows x64

[Inicio](README.md) · [Guía del editor](docs/uso.md) · [Pruebas y métricas](docs/validacion.md)

Usa PowerShell 7 desde la raíz del repositorio. Para evitar que los recursos de una versión anterior se mezclen con los nuevos, prepara los paquetes en una copia limpia.

## Requisitos

| Componente | Uso |
| --- | --- |
| Rust estable 1.97 o posterior, MSVC x64 | Aplicación y utilidades de consola |
| Visual Studio 2022 o posterior con C++ de escritorio y Windows SDK | Compilador, enlazador y bibliotecas de Windows |
| CMake, LLVM con `clang-cl` y `llvm-readobj`, NASM | Dependencias nativas y revisión de DLL |
| Python 3.12 x64 | Preparación de recursos durante el empaquetado |
| NSIS 3 | Instalador opcional |

## Compilación rápida

```powershell
git clone https://github.com/XaviDishScann/recrear-windows.git
Set-Location recrear-windows
.\compilar.ps1 -SoloCompilar -SinAvx2
```

El ejecutable se genera en `codigo/app/target/release/recrear-app.exe`. La primera ejecución de Cargo necesita conexión para obtener las dependencias. El script utiliza los archivos `Cargo.lock` y compila también las utilidades de consola.

## Paquete de escritorio

```powershell
.\compilar.ps1
```

El proceso prepara las fuentes, los idiomas, los modelos y las bibliotecas de Visual C++. Requiere acceso a Internet la primera vez. Al finalizar encontrarás en `entrega/` la aplicación, `Recrear-portable.zip` y, si está instalado NSIS, `Recrear-instalador.exe`. El ZIP debe extraerse completo. Para omitir las variantes optimizadas para x86-64-v3, añade `-SinAvx2`.

El paquete básico funciona sin los motores opcionales. Para incluirlos, prepáralos antes de ejecutar `compilar.ps1`.

| Componente | Ruta detectada | Preparación |
| --- | --- | --- |
| Solapes | `codigo/solapes/target/dist/motor` | [Compilar y empaquetar Solapes](codigo/solapes/README.md) |
| Óptico | `salida/optico-desarrollo/optico` | [Preparar el analizador](herramientas/fases/README.md). También requiere Solapes |

Para utilizar otras carpetas indica `-MotorSolapes` y `-MotorOptico`. Cada una debe contener el auxiliar y su carpeta `_internal`. El [Taller adicional](docs/uso.md#taller-opcional) se instala por separado.

## Pruebas locales

Las pruebas de biblioteca se ejecutan desde la raíz con el mismo compilador de C y la misma configuración de CMake que usa el script.

```powershell
$env:CC_x86_64_pc_windows_msvc = 'clang-cl'
$env:CMAKE_TOOLCHAIN_FILE = (Resolve-Path 'herramientas/recrear-msvc.cmake').Path.Replace('\','/')
$env:TURBOJPEG_SOURCE = 'vendor'
cargo test --release --locked --manifest-path codigo/app/Cargo.toml --lib
```

Para probar el ejecutable con una imagen y comprobar el guardado, consulta la [prueba de curvas ornamentales](docs/validacion.md#curvas-ornamentales). Las pruebas que emplean datos externos se documentan aparte.

Si una caché anterior de libjpeg-turbo usa el runtime estático y aparece un conflicto con `LIBCMT`, regenera esa dependencia con `cargo clean --release -p turbojpeg-sys --manifest-path codigo/app/Cargo.toml`. Para una carpeta de destino personalizada, utiliza el mismo `--target-dir` que al compilar.

## Integración continua

El [flujo de Windows](.github/workflows/windows.yml) compila en los cambios de `main` y en las solicitudes de integración. La ejecución manual genera los paquetes básicos y sus sumas SHA-256 para revisión.

La publicación de una candidata requiere una versión `X.Y.Z-rc.N` idéntica en `codigo/app/Cargo.toml`, su archivo de bloqueo y `codigo/instalador/recrear.nsi`. El mensaje de la confirmación en `main` debe incluir la marca `[publicar vX.Y.Z-rc.N]` con esa versión. El flujo comprueba la referencia y conserva las versiones ya publicadas.
