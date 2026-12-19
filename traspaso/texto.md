# Rama main: precisión del texto (fase 4 y objetivos 98 % / 96 %)

Última actualización: 2026-12-19 15:20 (hora del servidor, UTC). Commit de referencia: el de este archivo.

## Dónde está cada cosa

- `codigo/texto` (crate `recrear-texto`): lector (Tesseract 5.5.5 vía `tesseract-rs`), detección de documento
  (`doc.rs`), elección de tipografía (`afinar.rs`: criba de todas las caras del catálogo + afinado al subpíxel;
  `tipografia.rs`), capa editable (`editable.rs`, `svg_editable.rs`), fondo bajo el texto (`fondo.rs`),
  «Tipografía a medida» (`medida.rs`, `motor.rs`), PDF (`pdf.rs`, `pdf_doc.rs`, `sfnt.rs`), sesión para la app
  (`sesion.rs`: abrir, líneas, cambiar, pintar, SVG).
- `codigo/app`: botón «Editar texto», panel con una caja por línea (Enter aplica), exportar «SVG con texto
  editable». Prueba: `codigo/app/tests/texto.rs` (la corre `windows.yml`).
- `codigo/texto/src/bin/*`: pruebas y sondas (ver abajo).
- `pruebas/fase-4`: pruebas reales de la fase (app-texto, fuentes-sistema, pdf-y-tipografias, bateria, fontatlas,
  gdb, vde) y `herramientas/` (scripts de medida, comparación y bisección).
- `pruebas/benchmarks-texto`: resultados de los benchmarks de Xavi con README por benchmark.

## Compilar en Linux (para medir)

Tesseract: Windows usa 5.5.5 (compilado por `tesseract-rs`). En Linux, para igualarlo, se compiló Tesseract 5.5.5 +
Leptonica estáticos en `/tmp/work/t555` con su `.pc` en `/tmp/work/pc555` (la lib renombrada `libtesseract555.a`).
Si se pierde el contenedor: compilar 5.5.5 igual o usar el de sistema (5.3.4 lee casi igual, no idéntico).

    cd codigo/texto
    export PKG_CONFIG_PATH=/tmp/work/pc555/ CARGO_TARGET_DIR=/tmp/work/target_app
    nice cargo build --offline -j1 --release --bin <binario>     # 1,5–3 min por binario (LTO)
    # prueba de la app (5–16 min de compilación):
    cd ../app && cargo test -j1 --release --test texto --no-run
    RECREAR_PRUEBA_TEXTO_IMG=prueba/fase4/factura_0_003.png RECREAR_PRUEBA_SALIDA=/tmp/salida \
      RECREAR_FUENTES=<carpeta fuentes> RECREAR_TESSDATA=<tessdata> ./texto-<hash> --nocapture

Copiar cada binario a un nombre propio antes de usarlo (`cp target/.../prueba_vde /tmp/work/pvdeNN`) para poder
compilar mientras corre. Correr con `RECREAR_CPU_BASICA=1 OMP_THREAD_LIMIT=1`. La máquina tiene 4 núcleos y ~16 GB:
VDE y los 25 documentos usan ~3 GB cada uno; más de 4 trabajos a la vez acaban en OOM.

Fuentes y lector:
- app: `prueba/preparar_texto.py DESTINO` baja 215 familias libres de @fontsource (lista en
  `codigo/texto/fuentes_app.txt`, OFL/Apache/UFL, comprueba la licencia) y tessdata_fast eng+spa.
- catálogos de medida (en `/tmp/w`, se pierden): `fs` 114 familias (las de la web; batería y 25 documentos),
  `fs149` = fs + 35 OFL de FontAtlas, `fsv` las de VDE y PureDocBench, `ttf` TTF para la batería. Se rehacen con
  @fontsource (npm) igual que `preparar_texto.py`. tessdata en `/tmp/work/ocrx` (eng, spa).

## Benchmarks: cómo correr y medir

| Benchmark | Binario | Medida | Datos |
|---|---|---|---|
| 25 documentos (corpus de la web) | `prueba_documento FUENTES TESSDATA DOCS SALIDA` | `herramientas/evaldoc/comparar.py DOCS SALIDA WEB` | `recrear-prueba/tests/corpus/documentos`; salida web en `webout/documento` |
| Batería de 10 propiedades | `prueba_bateria FUENTES TESSDATA b200 SALIDA [casos]` | `bateria/medir.py b200 SALIDA TTF --variante af --salida x.json`, `herramientas/tabla.py` | se genera con `bateria/gen.py` (200 casos, train/holdout) |
| FontAtlas 300 (control rápido) | `prueba_fontatlas FUENTES TESSDATA bench/fa_sub salida.jsonl` | `herramientas/fa_cmp3.py antes.jsonl ahora.jsonl` | muestra de 300 de las 3000 |
| FontAtlas 3000 | ídem con `bench/fa` | `fontatlas/fa_medir.py` | FontAtlas-100K (CC BY 4.0) |
| VDE 380 | `prueba_vde FUENTES TESSDATA bench/vde/img SALIDA D0 D1` (en trozos) | `vde/vde_medir.py IMG SALIDA`, `herramientas/vde_medir2.py` (añade lectura del objetivo y caso a caso) | VDEBench (sin licencia declarada: solo para medir, nunca en el repo) |
| PureDocBench | `sonda_detect` página a página | `herramientas/pdb_medir.py` | `herramientas/pdb_bajar.sh` |
| GDB typography | `prueba_fontatlas` sobre plantillas | `gdb/g1_medir.py`, `gdb/g23_medir.py` | lica-world/GDB |
| Fuentes de Windows | `genera_sistema` + `prueba/fuentes_sistema.py` | en `texto-windows.yml` | Windows real |

Sonda de una página: `FIT=1 DOC=<catálogo> SALIDA=<dir> sonda_detect <tessdata> <imagen>`; familias acertadas
frente a la verdad de un documento: `herramientas/fam.py <doc> <dir>`.

## Resultados actuales (2026-12-19, entrenamiento / reserva)

- Batería: identidad (familia+grosor) 91,2 / 84,4 % (web 56,1 / 58,0); sustitución 0 px fuera, reserva 80,0 %.
- FontAtlas 3000: identidad exacta 88,8 / 89,0 % (web 41,2 / 42,8). FontAtlas 300: 273/300.
- 25 documentos: fuente correcta 487–488 de 582 líneas (83,7 %; web 346); exactas 470/582; CER 0,022.
- GDB typography-1: familia top-1 59,1 / 61,2 % (web 48,8 / 51,1).
- VDE 380: línea hallada 96,3 / 90,6 %; texto correcto 75,1 / 74,4 % (cambios 61,3 / 59,3 %, borrados 98,6 / 98,6 %);
  0 px fuera 68,8 / 73,3 %. VDE no trae la fuente verdadera: la fuente exacta se mide en los otros benchmarks.
- PureDocBench F1 de trigramas: limpio 87,5, digital degradado 78,3, real 66,5.
- Windows real, fuentes instaladas: 77/80 líneas idénticas píxel a píxel.

Lejos de los objetivos de Xavi (fuente exacta ≥ 98 %, texto correcto VDE ≥ 96 %): ese es el trabajo en curso.

## Interruptores útiles (variables de entorno)

`RECREAR_SIEMPRE_LIMPIA` (limpieza de tinta siempre, como antes de a95fccc), `RECREAR_DEPURA_LIMPIO` (imprime por qué
un fondo cuenta como limpio), `RECREAR_SIN_ARMONIA` (sin «una familia por documento»), `RECREAR_SIN_CAJA`,
`RECREAR_SIN_BANDA`, `RECREAR_SIN_FONDO_LOCAL`, `RECREAR_SIN_CLAVE`, `RECREAR_SIN_UNION`, `RECREAR_SIN_CRIBA`,
`RECREAR_SIN_AFINAR`, `RECREAR_SISTEMA` (añade fuentes instaladas), `RECREAR_DEPURA_TINTA=prefijo` (tinta en PGM).

## Historial reciente

- a95fccc: la limpieza de la tinta (fondo local, clave de color, caja leída, banda) solo con fondo sucio
  (`afinar::fondo_limpio`: color apartado, saltos en el borde, textura rugosa). carta_3_016 14→19/21,
  factura_4_023 26→29, factura_3_018 +4; carta_4_021 −3 y cv_4_022 −6 (fotos con brillos de color que pasan por
  limpias: pendiente). FontAtlas 273=273; batería igual en identidad.
- 231d87c: una familia por documento (armonía), margen de cuerpo de la criba, «—» sin caerse.
- 07bbf79: unión de gpu-fase5.

## En curso y siguiente

Rama de trabajo: `texto-trabajo` (cambios en prueba; pasan a `main` cuando la medida no empeora nada).

1. VDE, causas de los cambios fallidos en entrenamiento (46 de 119, `herramientas/vde_medir2.py`):
   - líneas de dos columnas juntadas en una por Tesseract (48350) → `doc::partir_columnas` (en texto-trabajo);
   - texto más largo metido a la fuerza: los espacios desaparecían (48311) → límite de un cuarto (en texto-trabajo);
   - grosor o familia equivocados en títulos (48350: negrita estrecha sale fina);
   - varias apariciones del mismo texto: se cambia otra (48669);
   - la medida tiene techo: el lector ya falla en la imagen objetivo en 16 de 119 (87 %), y recorta con la caja
     del objetivo (si nuestro texto es más pequeño o se coloca distinto, se corta: 48344).
   - títulos grandes con fuente muy distinta: 48422 «Review» (serif negra) sale Noto Sans Mono 200; investigando la
     tinta que mide la criba (`RECREAR_DEPURA_TINTA=/tmp/x/t` guarda la tinta de cada línea en PGM).
   Medición en curso (entrenamiento): VDE `vde_res7` con `bench/vde/img_train` (189), 25 documentos `pdoc9`,
   FontAtlas 300 `fa_sub40_0.jsonl`.
2. Arreglar las causas más frecuentes; medir siempre entrenamiento y reserva.
3. Fuente exacta hacia 98 %: FontAtlas, batería y 25 documentos (las fotos con brillos de color, carta_4_021 y
   cv_4_022, pierden con a95fccc).
4. Referencias de Chrome 153 para la fase 6 (pedidas por gpu-fase5): `herramientas/referencias_guardia.js`
   (copia de `gpu/fase6/referencias.js` que lanza un Chrome por archivo, porque bajo qemu con `--single-process`
   cerrar el contexto cierra el navegador). Chrome 153: `chrome-headless-shell-linux64.zip` de Chrome for Testing,
   en `/tmp/work/cft/hs`, arrancado con `/tmp/work/cft/chq.sh`
   (`qemu-x86_64 -cpu Haswell-noTSX ... --single-process --no-zygote --no-sandbox`). Uso:
   `cd /mnt/project-files/recrear-windows/gpu/fase6 && NODE_PATH=/opt/node-tools/node_modules node <script> /tmp/src/Recrear --chrome /tmp/work/cft/chq.sh`.
   En marcha: 98 de 181 hechas.
