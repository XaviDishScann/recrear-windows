# Interacción y precisión visual del Estudio

**21 de diciembre de 2026.** Las [pruebas de interfaz](../../../codigo/app/src/app/estudio_pruebas.rs) abren el componente real de eframe en egui_kittest, simulan pulsaciones y movimientos de ratón y leen el estado resultante. Las capturas de verificación se generaron en Linux con Vulkan por software y datos sintéticos. La integración con el escritorio de Windows y las búsquedas externas requieren comprobaciones independientes.

## Lupa

**L** abre la lupa. **F** fija la posición o vuelve a seguir el cursor. Las tres ventanas muestran la misma región. El naranja indica que difiere al menos un canal RGBA. Las cifras de la tercera ventana son diferencias absolutas por canal. La cuenta general del lienzo compara RGB.


El ejemplo contiene tres rectángulos de 12 × 16, 24 × 26 y 36 × 20 píxeles. Al recolorearlos cambian 1 536 de los 24 000 píxeles, por lo que coincide el 93,60 %. En el punto fijado, el original vale (39, 87, 184, 255), la edición (255, 0, 0, 255) y la diferencia (216, 87, 184, 0).

La prueba recorre una frontera entre fondo y tinta en el fotograma renderizado. Compara un píxel de origen completo a cada lado en 4×, 8× y 16× para las tres ventanas, en tema oscuro a 640 × 650 y claro a 1 152 × 800. Los 336 píxeles de pantalla comprobados dieron el RGBA esperado. Esta comprobación detecta si el filtro de ampliación mezcla vecinos.


## Edición

| Prueba | Comprobación |
|---|---|
| Alineación y reparto | Las referencias se pintan con coordenadas enteras sin usar el renderizador de la aplicación. Se comparan los 24 000 píxeles después de alinear, distribuir por centros o por huecos, deshacer, rehacer y centrar el conjunto. |
| Aplicar y cancelar | Al volver a abrir el Estudio y cancelar una segunda edición se conservan la imagen, el recuento y el SVG aceptados previamente. |
| Ventana compacta | Se comprueban posición y nombres accesibles de controles a 640, 800, 1 024 y 1 280 píxeles de ancho en ambos temas. |
| Selección y arrastre | Las piezas de una zona cuentan como una unidad. Un arrastre rápido comienza en el punto de pulsación y Esc lo cancela sin añadir una entrada al historial. |
| Texto | Se verifica la posición del cursor en «Año 2025», la sustitución de la última cifra y la separación del foco entre búsqueda, inspector y lienzo. |

## Identificación de fuentes

Se prueba la selección manual sin OCR y se verifica que el PNG contiene los 19 872 píxeles esperados del original, incluso tras recolorear la selección. La prueba de envío sustituye el servicio por un receptor local. Verifica que solo recibe el recorte tras la confirmación. En modo local se comprueba que siguen disponibles copiar y guardar, y que no aparecen enlaces externos ni el campo de la clave. Con el modal abierto, Supr y Ctrl+S no borran elementos ni exportan la escena.

La prueba tipográfica usa una familia Inter incorporada y dos líneas sintéticas, «Factura» y «2026 Norte». Comprueba el flujo de transcripción, contraste, aplicación de peso y deshacer. Una sola familia en el catálogo de prueba permite verificar ese recorrido, pero no estimar la tasa de acierto entre familias. La prueba sin catálogo activo comprueba que se comunica el error de una transcripción demasiado larga y se conserva la escena.

El ensayo con dos líneas llega hasta la aplicación de Inter 400 y el deshacer del cambio. También se ejercita la ruta sin catálogo ligado al documento. No se envían muestras a Internet. El modo local impide hacerlo tanto en el panel como en el cliente HTTP.

## Repetición

En PowerShell desde la raíz del repositorio, con el [entorno de compilación](../../../COMPILAR.md) preparado y un adaptador gráfico compatible con wgpu, se pueden regenerar las capturas en una carpeta temporal.

```powershell
$env:RECREAR_CAPTURAS_ESTUDIO = Join-Path $env:TEMP 'recrear-estudio'
cargo test --manifest-path codigo/app/Cargo.toml --locked --release --lib app::estudio_pruebas -- --test-threads=1
```

Sin esa variable las pruebas comprueban el estado y las lecturas de la interfaz, pero omiten las capturas y el muestreo de los 336 píxeles del fotograma. No hace falta una clave de WhatFontIs.

## Prueba de la ventana con eventos (22-dic)

Prueba: `codigo/app/tests/estudio.rs` (ventana real con egui_kittest, eventos de ratón y teclado, pasos de 1/60 s).
Imagen: `prueba/imagenes/openmoji_castillo.png` (o RECREAR_PRUEBA_IMG). Resultado del 22-dic sobre main c75a9cf: 24 de 24 bien
(`estudio_interfaz.txt`):
- rueda acerca (117,6 % → 1115,8 %) y el punto bajo el ratón no se mueve; botón central y espacio + arrastrar mueven la vista;
- teclas 1 (100 %), 0 (ajustar), + y −; clic en el % = ajustar; doble clic = escribir 250 %; botones + y −;
- nombres de «Elegir» y «Texto» al pasar el ratón;
- elegir una pieza y arrastrarla (16 movimientos, 20 ms), zonas = todo tras arrastrar, Ctrl+Z, Ctrl+Mayús+Z, flechas,
  texto nuevo «Hola», Listo, y el SVG exportado lleva la pieza movida.

Ojo: egui_kittest avanza 0,25 s por paso por defecto; con eso un doble clic nunca llega a serlo (el límite de egui es 0,3 s).
La prueba usa `with_step_dt(1.0 / 60.0)`.

Cómo correrla: `cd codigo/app && RECREAR_FUENTES=~/rec_texto/fuentes RECREAR_PRUEBA_SALIDA=/tmp/int cargo test --release --test estudio -- --nocapture`
