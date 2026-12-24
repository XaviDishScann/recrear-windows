# Análisis óptico opcional

El analizador usa [Solapes](../../codigo/solapes/README.md) y trabaja en el equipo. El visor muestra el historial, la cobertura y los pasos de separación. Para reabrir una sesión se necesita la imagen original.

## Flujo de ejecución

1. Se estima el tipo de fondo y se selecciona una partición inicial. El motor de superficies trabaja con curvas. Para los demás tipos se solicita una propuesta al motor Solapes incluido en la misma distribución.
2. Se calculan contactos a las escalas 1, 2 y 4. Las coordenadas finales permanecen en la rejilla original.
3. Se resuelve el multicut con relaciones a distancia. Los límites de nodos y rondas pueden dejar una solución factible. La evidencia guarda el estado del optimizador, los vetos y el desacuerdo entre particiones. El desacuerdo de un contacto con fracción de votos p es 4p(1−p). Es una medida de discrepancia sin calibrar.
4. Se comparan perfiles y oscilaciones locales. Los cambios requieren soporte de textura y deben conservar la topología local.
5. Se consideran cortes por exposición parcial. Las uniones en T sustentan el orden relativo. Las curvas ocultas quedan como hipótesis, sin pintar el fondo.
6. La mezcla en luz lineal se regulariza mediante un laplaciano disperso y gradiente conjugado. La cobertura estimada se guarda por separado y conserva el propietario discreto. El desplazamiento es una aproximación local.
7. Los ciclos de semiaristas delimitan regiones y huecos. Se adaptan las cúbicas a los tramos cortos y a las uniones. Un SVG contiene colores medios, el otro mantiene la textura original en recortes. Esta etapa conserva los centros de píxel y puede conservar escalones del mapa.
8. La ejecución reutiliza la partición y opera por cajas y franjas cuando es posible. La sesión se publica al verificar la reapertura y el mapa. El registro guarda deltas, decisiones, hipótesis alternativas y huellas. Una propuesta rechazada puede hacer que aparezcan más de ocho filas.

## Preparar el auxiliar en Windows x64

Prepara primero Solapes. Desde la raíz del repositorio, usa un entorno de Python 3.12 con Tcl/Tk y una carpeta de salida nueva.

```powershell
py -3.12 -m venv ./salida/venv
./salida/venv/Scripts/python.exe -m pip install numpy scipy opencv-python-headless Pillow pyinstaller
./herramientas/fases/empaquetar.ps1
./compilar.ps1 -SinAvx2
```

El auxiliar queda en `salida/optico-desarrollo/optico`. Para utilizar otra ruta, indica `-MotorOptico` y `-MotorSolapes` al compilar el paquete.

[Guía de uso](LEEME-OPTICO.txt) · [Compilación](../../COMPILAR.md)
