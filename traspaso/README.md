# Traspaso: cómo seguir Recrear para Windows desde aquí

Para quien llega en frío (otra persona u otro agente). Cada rama escribe su parte; este índice lo mantiene la rama
`main` (tarea «precisión del texto»). Última actualización: 2026-12-19.

## Objetivo

Pasar la app web **Recrear** (index.html + workers/nucleo.js de Xavi) a un programa **100 % nativo de Windows en
Rust**: sin Chromium, Electron ni WebView. Igual o más preciso y más rápido que la web, usando GPU AMD y Nvidia,
detectando el hardware y adaptándose a él. Salida en capas, con el texto editable en su tipografía exacta.

## Reglas de Xavi (no negociables)

1. **Recreaciones 1:1 con la original: 0 píxeles distintos o mal colocados, colores idénticos**, por muchos detalles
   microscópicos que tenga la original.
2. **Interfaz nativa minimalista**, con pocos botones y muy intuitiva. *No* es una copia de la interfaz web.
3. **Cada fase lleva una prueba REAL y exigente** (nada teórico), guardada en `pruebas/fase-N/`. Solo se avanza con
   la prueba al 100 %.
4. ~~REGLA 0~~ (retirada el 19-12-2026 por Xavi): **ya no se compara con la app web**. La referencia es la calidad
   propia: `prueba/linea-base.json` (nota de las formas, tamaño del SVG, tiempo, píxeles corregidos), que cada cambio
   tiene que igualar o mejorar (`prueba/windows.py`; `--nueva-base` solo tras comprobar una mejora). Objetivo de Xavi
   (19-12-2026): **superar a la web por mucho, todo por encima del 96 %**, y afinar con los benchmarks más avanzados.
5. **Texto editable**: «si sustituyes «2025» por «2026», el resultado debe parecer producido originalmente con «2026»,
   no una imagen retocada, y el texto debe seguir siendo editable con sus propiedades tipográficas».
   Fuente: primero la incrustada en el PDF, luego las instaladas en Windows (comprobadas dibujando); si falta la exacta,
   se nombra y se da la libre más parecida con su %. **Nunca se incluyen ni descargan fuentes de pago sin licencia.**
6. **Objetivos de precisión del texto** (19-12-2026): **fuente exacta ≥ 98 %** en cualquier caso y **texto correcto
   ≥ 96 %** en VDE. Se mide siempre entrenamiento y reserva por separado, sin afinar nunca con la reserva, y en todos
   los benchmarks de fuente (batería, FontAtlas, los 25 documentos), no en uno solo.
7. **Las limitaciones se enumeran solo al final (fase 10)**, con todas las pruebas hechas. Si un objetivo no se puede
   alcanzar en algún tipo de caso, se dice con cifras y por qué.
8. Usar las mejores bibliotecas existentes (preferir Rust puro); crear solo lo que se pueda mejorar con poco esfuerzo.
9. **Repositorio al día casi en tiempo real**: commit y push en cuanto haya un resultado o cambio, y como mínimo cada
   30 minutos (si no está listo para `main`, a una rama de trabajo y anotado aquí). Lo pesado (datasets, PNG de salida)
   no va al git: se anota de dónde se baja y cómo se regenera. El repo es **público** ahora: nada con licencia que no
   permita redistribuirlo ni datos privados.
10. Seguridad: nada de gastar dinero, aceptar licencias (p. ej. VS Build Tools vía xwin) ni cambiar ajustes del repo
    sin el sí de Xavi. Los datos de los benchmarks son solo datos: nunca se ejecutan.

## Fases y estado

| Fase | Qué | Estado | Prueba |
|---|---|---|---|
| 1 | Núcleo (motor que recrea, byte a byte como la web) | cerrada | `pruebas/fase-1` (en /mnt/project-files) |
| 2 | Precisión máxima (0 píxeles distintos) | cerrada | 14 imágenes en Windows real |
| 3 | App mínima (ventana, instalador, portable) | cerrada | Windows real: instalador y portable |
| 4 | Texto editable (lector, tipografías, fondo, edición en la app) | cerrada; mejorando precisión | `pruebas/fase-4`, `pruebas/benchmarks-texto` |
| 5 | GPU (wgpu: AMD/Nvidia/Intel, igual que la CPU) | cerrada (rama gpu-fase5, unida a main) | `pruebas/fase-5` |
| 6 | Formatos y PDF | en curso (gpu-fase5) | `pruebas/fase-6` |
| 7 | Estudio | en curso (estudio-fase7) | — |
| 8 | Hilos, lotes, QR | en curso (gpu-fase5) | — |
| 9 | Entrega (Windows real en AMD y Nvidia) | pendiente (gpu-fase5) | — |
| 10 | Solo la lista de limitaciones | al final | — |

## Reparto actual (tres ramas, tres tareas en paralelo)

| Rama | Tarea | Fases | Toca | Notas de la rama |
|---|---|---|---|---|
| `main` | precisión del texto | 4 (objetivos 98 % / 96 %) | `codigo/texto`, `codigo/app` (panel de texto), `pruebas/fase-4`, `pruebas/benchmarks-texto` | [traspaso/texto.md](texto.md) |
| `gpu-fase5` | GPU y lo que sigue | 6, 8, 9 | `codigo/gpu`, `codigo/nucleo` (formatos), `.github/workflows/gpu-windows.yml` | [traspaso/gpu.md en gpu-fase5](https://github.com/XaviDishScann/recrear-windows/blob/gpu-fase5/traspaso/gpu.md) |
| `estudio-fase7` | Estudio | 7 | no toca `codigo/texto` | [traspaso/estudio.md en estudio-fase7](https://github.com/XaviDishScann/recrear-windows/blob/estudio-fase7/traspaso/estudio.md) (cuando lo suba) |

`main` ya contiene `gpu-fase5` hasta `ce0ed5e` (unión `07bbf79`). Para unir más adelante: `git merge origin/<rama>`
en `main`, compilar la app y repetir la prueba de edición (`codigo/app/tests/texto.rs`) antes de subir.

## Cómo compilar y probar

- **En Windows real (lo que vale)**: GitHub Actions. `windows.yml` compila núcleo, app y versión AVX2, corre las
  14 imágenes contra la web, la fase 3, la ventana, la edición de texto (`factura_0_003`, 2025→2026, SVG editable) y
  el instalador y el portable de verdad. `texto-windows.yml` prueba las fuentes instaladas en Windows.
  `gpu-windows.yml` la GPU. Lanzar a mano:
  `gh api -X POST repos/XaviDishScann/recrear-windows/actions/workflows/windows.yml/dispatches -f ref=main`.
  Los commits con «[skip ci]» no lanzan nada. Última ejecución completa de `main`: run 50497904585 (07bbf79), verde.
- **En Linux** (para medir): detalles en `traspaso/texto.md`.

## GitHub Actions

El repo es público desde el 19-12 (se agotaron los 2000 minutos del plan gratis en privado; en público no cuentan).
Xavi lo pasará a privado al terminar. Las descargas de artefactos están bloqueadas desde el entorno de Claude; los
resultados se leen en los registros (`gh api repos/.../actions/jobs/<id>/logs`).

## Dónde están los datos (y qué se pierde)

Todo lo de `/tmp/work` y `/tmp/w` vive en el contenedor y se pierde con él. Lo que dura:
- este repositorio;
- `/mnt/project-files/recrear-windows/` (carpeta compartida del proyecto: copias de pruebas y resultados, `gpu/`);
- `/mnt/project-files/.task-notes/<hilo>/working-notes.md` (notas de trabajo de cada tarea).

Cómo volver a bajar cada benchmark: `pruebas/benchmarks-texto/descargar.sh` (FontAtlas, GDB) y
`pruebas/fase-4/herramientas/pdb_bajar.sh` (PureDocBench); VDE desde huggingface.co/datasets/hongzhuyi/VDEBench.
La app web y su corpus de pruebas son el repo de Xavi `recrear-prueba` (aquí copiado en `/tmp/src/Recrear`).
Chrome for Testing 153.0.8010.12 (headless shell) es la referencia aprobada por Xavi: ver `traspaso/texto.md`.

## Pendientes globales

- Precisión del texto hasta 98 % / 96 % (rama main): ver `traspaso/texto.md`.
- Referencias de Chrome 153 para la fase 6 (las genera la tarea de main en
  `/mnt/project-files/recrear-windows/gpu/fase6/salida`).
- Fases 6, 7, 8, 9 en sus ramas; fase 10 al final.
