# Traspaso: rama `gpu-fase5` (fases 5, 6, 8 y 9)

Última actualización: 2026-12-19 15:10 (hora de Bolivia, UTC−4). Quien siga, que actualice este archivo
y haga commit y push en cuanto termine algo, y como mínimo cada 30 minutos.

Reparto (decisión de Xavi, 19-dic): esta rama hace las fases 5, 6, 8 y luego la 9. La fase 7 (Estudio)
la lleva otra tarea en `estudio-fase7`. La fase 4 (texto) está en `main` y ya unió esta rama hasta
`ce0ed5e` (commit `07bbf79`); esta rama trajo `main` de vuelta en `9e28b3a`.

Criterio de todo: resultado idéntico al de la app web (0 píxeles distintos, mismo texto, mismo error).
Lo que no puede ser idéntico se queda en CPU o se anota como diferencia.

## Estado

| Fase | Hecho | Cifras | Falta |
|---|---|---|---|
| 5 GPU | `codigo/gpu` (crate `recrear-gpu`), enchufe `codigo/nucleo/src/comparar.rs` | corpus < 100 000 px: 335 imágenes, 230 iguales y 105 fallan igual (archivos dañados), 0 distintas. ≥ 100 000 px: 69 de 119 revisadas, 0 distintas (sigue). Windows WARP en GitHub: 14/14 | terminar las 50 grandes; probar en el PC de Xavi con GPU AMD (fase 9); enganchar `recrear_gpu::enchufe::instalar()` en la app y la vista Diferencias (toca `codigo/app`, ahora libre tras unir) |
| 6 Formatos | `formatos.rs` (sniff, PSD, SVGZ), `tiff_utif.rs` (UTIF.js), `jpeg_utif.rs` (JPEG de pdf.js dentro de UTIF) | sniff 5199+273 iguales; PSD 215 iguales; TIFF 589: 473 abren igual, 100 fallan igual, 16 la web se cuelga; JPEG 1045 iguales; TIFF con JPEG 429: 218+209 iguales, 1 web colgada, 1 tope de memoria | SVG, PDF, WebP, GIF, BMP, ICO, AVIF: esperan referencias de Chrome 153 (abajo); DNG sin pérdida y RAW (32767/34713/32803) sin portar; `ciega.js` |
| 8 Lotes | `codigo/lotes`: `qr.rs`, `js.rs`, `xml.rs`, `datos.rs` | QR 1104 + 703 vectores; CSV/JSON 161 + 4 de la web; Excel 31 + 96 alterados (25 con XML roto sin juzgar); funciones de conectar y nombrar 1980 vectores: todo igual | generar PDF/PNG/SVG por registro y la revisión (no cabe, QR no cabe): necesita el dibujo y Chrome; plantilla, realismo, hilos, paridad con el servidor |
| 9 Entrega | — | — | después de 6 y 8 |

Detalle por fase: `pruebas/fase-5/README.md`, `pruebas/fase-6/README.md`, `pruebas/fase-8/README.md`.
Resultados crudos (jsonl/tsv) en `pruebas/fase-*/resultados/`.

## En qué espero

Referencias de Chrome 153. La tarea de la fase 4 tiene Chrome for Testing 153.0.8010.12 (headless shell,
con qemu `-cpu Haswell-noTSX`, en su contenedor `/tmp/work/cft`) y las está sacando con mi guion:

- Entradas: `/mnt/project-files/recrear-windows/gpu/fase6/entradas/` (181 archivos; para regenerarlas,
  ver «Datos»).
- Guion: `pruebas/herramientas-gpu/fase6/referencias.js` (copia en `/mnt/.../gpu/fase6/`).
  `node referencias.js RAIZ_APP_WEB --chrome ENVOLTORIO` deja en `fase6/salida/` un `.json` por archivo
  (`abierto, w, h, dpi, pdf, vec, nota`) y un `.rgba` con `rlOrig()` (A.w × A.h × 4).
- Con eso: comparar contra `recrear_nucleo::entrada::abrir_con_nombre` y portar lo que falte.

Este entorno no puede bajar navegadores (está bloqueado a propósito; no rodearlo). El host de los
artefactos de GitHub (blob.core.windows.net) también está bloqueado: leer los registros de los jobs con
`gh api repos/XaviDishScann/recrear-windows/actions/jobs/ID/logs`.

## Datos

- Corpus: `/mnt/project-files/recrear-prueba/corpus/{train,holdout}` (PNG, JPG, 1679 SVG, 3067 PDF).
- Código de la app web (privado de Xavi, NO subir al repo público): zip en
  `/mnt/project-files/uploads/hearth/249d7769-6c69-400c-80a7-0ec96e2ef99d`; las herramientas esperan
  `index.html`, `libs/` y `tests/` descomprimidos en `/home/claude/web/Recrear`.
- Node 22 hace de «la web» para todo lo que no dibuja (mismo V8 que Chrome para estas funciones).
  `npm install @xmldom/xmldom` en `/tmp/npmt` (la prueba de Excel la usa como DOMParser; solo vale con
  XML bien formado).
- Todo lo generado se rehace con los scripts (semillas fijas):
  - fase 6: `fase6/gen.py` (detección de formato y PSD), `gen_tif.py` (TIFF), JPEG y TIFF con JPEG con los
    bloques de Python que hay en `fase6/` (ver README); entradas de Chrome: generar como en
    `/mnt/.../gpu/fase6/entradas` (WebP/GIF/BMP/ICO/AVIF con Pillow 13 desde los PNG de holdout, más
    `tests/gen_subida.py --salida`, más 30 SVG y 30 PDF al azar con `random.seed(4)`).
  - fase 8: `fase8/gen_casos.py`, `gen_xlsx.py` (openpyxl y xlsxwriter), `fun.js` y `qrfun.js` escriben
    los vectores con el resultado de la web.

## Cómo correr las pruebas

Herramientas en `pruebas/herramientas-gpu/` (tienen rutas absolutas `/home/claude/w/...` y
`/home/claude/web/Recrear`: copiar `fase5/*` a `/home/claude/w/`, `fase6/*` a `/home/claude/w/fmt/`,
`fase8/*` a `/home/claude/w/lot/`, o cambiar las rutas).

- Fase 5 (GPU = CPU):
  - `cd codigo/gpu && cargo test --release` (GPU contra CPU en imágenes al azar; con lavapipe:
    `apt install mesa-vulkan-drivers vulkan-tools`).
  - Corpus: compilar `recrear_pm` y `zz_solo_exacta` (`fase5/zz_solo_exacta.rs`, va en
    `codigo/nucleo/src/bin/`) en un worktree de `231d87c` → `/home/claude/base-target/release/`;
    `lista.py` hace `lista.tsv`; `correr.sh` (< 100 000 px, pm completo) y `DESDE=335 grande.sh`
    (grandes, por partes); `resumir.py` y `resumir_grande.py` cuentan. Variables:
    `RECREAR_GPU_SOFTWARE=1 RECREAR_GPU_MIN_PX=0` para usar la GPU emulada.
  - Windows: flujo `.github/workflows/gpu-windows.yml` (`prueba/gpu.py`), corre solo en cada push sin
    `[skip ci]`.
- Fase 6: `cargo build --release --bin sonda_formatos --bin sonda_jpeg` en `codigo/nucleo`;
  `corre_tif.sh` / `utif.js` / `jpeg.js` sacan lo de la web, `SONDA_TIFF=1 sonda_formatos` y
  `sonda_jpeg` lo nativo, `cmp_tif.py` / `cmp_tifj.py` / `cmp_jpg.py` comparan.
- Fase 8: en `codigo/lotes`, `cargo build --release`; `correr.sh CARPETA` + `cmp.py CARPETA` para
  archivos de datos; `node fun.js` + `prueba_fun fun.json`; `node qrfun.js` + `prueba_qr qrfun.json`.

## Avisos para quien siga

- No activar el backend `zlib-rs` de `flate2` en nada que entre en la app: `png` usa `flate2` y cambiaría
  los bytes de los PNG. `codigo/lotes` usa el crate `zlib-rs` directamente.
- `codigo/nucleo` añadió `regex` y `flate2`: por eso `codigo/app/Cargo.lock` y `codigo/texto/Cargo.lock`
  llevan 2 líneas más (ya en main).
- El repo es público: nada del código de la web ni datos privados.
- Notas de trabajo largas: `/mnt/project-files/.task-notes/cmsg_01TY8aWBeeKTiamhaAAyTZMNCimHPR2ncyopegJwNG9LVC/working-notes.md`.
