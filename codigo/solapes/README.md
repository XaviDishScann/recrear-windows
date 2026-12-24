# Solapes

Motor local opcional de Recrear para dividir una imagen en regiones. El programa
lee una imagen RGB opaca de 8 bits por canal y guarda un PNG de etiquetas de
16 bits a la resolución original. Cada identificador representa una región.
Recrear usa esas etiquetas para organizar las capas.

## Compilar en Windows x64

Necesitas Rust estable con MSVC, las herramientas de C++ de Visual Studio y
Python 3.12 de 64 bits. Ejecuta estos comandos en PowerShell desde la raíz
del repositorio.

```powershell
Push-Location codigo/solapes
py -3.12 -m venv .venv
.\.venv\Scripts\python.exe -m pip install -r requirements.txt
cargo build --release --locked --bins --target-dir target
.\.venv\Scripts\python.exe -B compilar.py
Pop-Location
```

Los tres binarios Rust usan la biblioteca estándar. NumPy y OpenCV procesan
las matrices de imagen. PyInstaller reúne el intérprete, los binarios y las
licencias en `codigo/solapes/target/dist/motor`. Para repetir el empaquetado,
indica una carpeta de destino nueva con `compilar.py --destino RUTA`.

## Integrar en Recrear

Incluye el motor al preparar la distribución desde la raíz del repositorio.

```powershell
.\compilar.ps1 -MotorSolapes (Resolve-Path .\codigo\solapes\target\dist\motor).Path
```

También puedes colocar la carpeta `motor` completa junto a `Recrear.exe`.
Mantén `motor.exe` y `_internal` juntos. El equipo de destino puede ejecutar
Solapes sin instalar Python ni conectarse a la red.

Para comprobar el auxiliar con una imagen incluida en el código fuente,
elige un destino PNG nuevo.

```powershell
.\codigo\solapes\target\dist\motor\motor.exe .\codigo\app\comprobar\texto.png .\codigo\solapes\target\etiquetas.png
```
