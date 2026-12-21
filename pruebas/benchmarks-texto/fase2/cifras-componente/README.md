# Identificación de cifras con la caja y el texto conocidos

Esta prueba aísla la identificación de la familia, el peso y el cuerpo. La [prueba de ciclo completo](../CIFRAS.md) incluye la lectura OCR y la edición de la geometría de cada línea. No se pueden trasladar a ese ciclo los porcentajes de este componente.

Medición del 21 de diciembre de 2026 en Linux x86_64 con Rust 1.100.1, Skia 0.159.0, 215 familias de catálogo y sin las instaladas del sistema. La prueba genera 48 documentos distintos en 12 familias y dos pistas por documento, PNG y JPEG. Se ajustó el algoritmo únicamente con los 24 documentos de entrenamiento. Las imágenes de cada par son dos versiones del mismo contenido.

Se enlazó la prueba de Rust de `doc.rs` y `doc/cifras.rs` con las bibliotecas de la revisión `0901855` (tract 0.21.21). El ensayo no invoca la red neuronal. Los comandos de abajo permiten repetirla con las dependencias actuales de la aplicación.

| Parte y pista | Familia exacta por página | Peso exacto por página | Cuerpo exacto por línea |
|---|---:|---:|---:|
| Entrenamiento PNG | 22/24 | 24/24 | 577/577 |
| Entrenamiento JPEG | 22/24 | 24/24 | 577/577 |
| Reserva PNG | 23/24 | 24/24 | 568/582 |
| Reserva JPEG | 23/24 | 24/24 | 552/582 |

En reserva, la familia acertó el 95,83 % en cada pista. El peso acertó el 100 %. El cuerpo coincidió al píxel en el 97,59 % de las líneas PNG y el 94,85 % de las JPEG. Los 44 fallos de cuerpo se concentraron en tres documentos. Los dos errores de familia correspondieron al mismo documento, con dos niveles de compresión. Las 88 líneas de fecha y los 218 importes de reserva, contando ambas pistas, acertaron en cuerpo. En una prueba adicional con una tabla de fuentes mixtas, el voto conservó la fecha en Cousine negrita, el importe en Tinos y cuatro coordenadas en Arimo.

## Reproducción

Desde la raíz, con el catálogo descomprimido en `RECREAR_FUENTES`, Python con Pillow y RAQM y las dependencias del proyecto disponibles, se puede ejecutar en PowerShell lo siguiente.

```powershell
$env:RECREAR_CIFRAS = Join-Path $env:TEMP 'recrear-cifras-48'
python -I pruebas/benchmarks-texto/fase2/cifras_generar.py $env:RECREAR_FUENTES $env:RECREAR_CIFRAS --n 48
foreach ($parte in @('train','holdout')) {
    $env:RECREAR_PARTE = $parte
    cargo test --manifest-path codigo/texto/Cargo.toml --release --lib identificar_cifras_con_cajas_conocidas -- --ignored --nocapture
}
cargo test --manifest-path codigo/texto/Cargo.toml --release --lib conserva_fechas_e_importes -- --ignored --nocapture
```

El ensayo de identificación usa como entradas solamente el texto y su caja. Contrasta caras normales y negritas de las familias habituales disponibles en el catálogo, toma las primeras diez líneas medibles para elegir una cara y vuelve a medir el cuerpo de todas. No utiliza las referencias de familia, peso ni cuerpo para buscar. Cuenta como fallo cada abstención y cada caja sin medida. El test de Rust comprueba la ejecución y emite las observaciones por página, sin asignar una nota por el mero hecho de terminar. Los registros [train.jsonl](train.jsonl) y [holdout.jsonl](holdout.jsonl) corresponden a las líneas de salida con prefijo `CIFRAS `, quitado el prefijo.

El dibujo con ajuste a la cuadrícula depende de Skia y del sistema. Estos valores requieren nueva medición en Windows con el catálogo desplegado allí.
