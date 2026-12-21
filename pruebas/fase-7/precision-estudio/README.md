# Precisión del Estudio · 21 de diciembre de 2026

La anchura elegida en el inspector se aplicaba al calcular la caja, pero se perdía al pintar las letras. El clic se resolvía midiendo prefijos y repartiendo el ancho de forma proporcional, lo que desplazaba el cursor al justificar una línea. Ahora se dibuja con la misma escala que en el editor de texto y se consultan las posiciones de los glifos del tramo completo.

| Medida de [escala.rs](../../../codigo/estudio/tests/escala.rs) | Base `0901855` | Estudio corregido |
|---|---:|---:|
| Escenas con todos los píxeles RGBA idénticos | 18/90 (20 %) | 90/90 (100 %) |
| Píxeles distintos en 5 443 200 comparados | 88 667 | 0 |
| Índices de inserción correctos en clics simulados | 2 088/2 268 (92,06 %) | 2 268/2 268 (100 %) |

Se compararon `0901855` y el código del Estudio de `11df9c6` en Linux x86-64 con Rust 1.100.1, reutilizando los mismos binarios de las dependencias de la base para aislar el cambio en `codigo/estudio`. Las fuentes fueron Arimo, Tinos y Montserrat de Fontsource 5.3.1, peso 400.

- **Renderizado.** Se comparó el lienzo tras cada ajuste con el render completo de `recrear_texto::editable::pintar`, sin tolerancia. Se cruzaron tres familias, tres giros (−12°, 0°, 9°), dos interletrajes (0, 65) y cinco anchos (62,5 %, 85 %, 100 %, 112,5 %, 140 %). Cada imagen de 420 × 144 contiene «AV ñ 2026». Los 18 aciertos originales corresponden al ancho natural.
- **Clic.** El origen horizontal procede de `Cara::trazo_sin` y el índice esperado del orden del texto de entrada. Se probaron 21 caracteres de dos líneas a tres alturas, con las mismas familias, giros e interletrajes, ancho del 85 % y dos espaciados de palabra (0 y 13 px).

Son pruebas internas controladas. Los dos recorridos comparten el motor tipográfico. El resultado no mide OCR, reconocimiento de familia, fidelidad de una edición sobre una fotografía ni interacción humana con la ventana.

## Repetir la comparación

En PowerShell, desde la raíz del repositorio con el entorno de [compilación](../../../COMPILAR.md) preparado, crear una copia temporal de la base. Las dos aserciones de precisión deben fallar en la primera ejecución y pasar en la segunda. Solo cambia el código fuente del Estudio entre ambas.

```powershell
$dir = Join-Path $env:TEMP ("recrear-ab-" + [guid]::NewGuid())
git worktree add --detach $dir 0901855334662f0597bc8cf3204afc816b4e3fe4
$crate = Join-Path $dir "codigo/estudio"
python prueba/preparar_texto.py "$dir/datos"
$env:RECREAR_FUENTES = "$dir/datos/fuentes"
git archive --format=zip --output="$dir/pruebas.zip" 11df9c69dc5bcbda0f125e2d5035fff1f3024323 codigo/estudio/tests/escala.rs codigo/estudio/tests/comun
Expand-Archive "$dir/pruebas.zip" "$dir" -Force
cargo test --manifest-path "$crate/Cargo.toml" --release --locked --test escala -- --nocapture --test-threads=1
git archive --format=zip --output="$dir/estudio.zip" 11df9c69dc5bcbda0f125e2d5035fff1f3024323 codigo/estudio/src
Expand-Archive "$dir/estudio.zip" "$dir" -Force
cargo test --manifest-path "$crate/Cargo.toml" --release --locked --test escala -- --nocapture --test-threads=1
```

En la versión actual, [edicion.rs](../../../codigo/estudio/tests/edicion.rs) añade diez pruebas de operaciones de edición, entre ellas el centrado preciso de una selección mixta con texto girado, el reparto con piezas solapadas, la copia de zonas y la restauración de píxeles y SVG al cancelar.
