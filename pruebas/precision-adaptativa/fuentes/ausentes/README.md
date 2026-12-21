# Qué propone el panel cuando falta la familia real

Se usaron los 56 recortes de [reserva](../medida-reserva.json) y sus transcripciones exactas. En cada ejecución, [la prueba](medir.rs) elimina del catálogo la familia de referencia con todos sus pesos y estilos antes de llamar a la comparación local. Cada búsqueda vuelve a comparar la imagen con 14 de las 15 familias. La comprobación falla si el catálogo no contenía la familia esperada o si la devuelve entre las finalistas.

El [informe](reserva.json) recoge todas las caras finalistas por recorte en orden de error y conserva también las consultas sin propuesta. Sus columnas son familia, peso, cursiva, error relativo de tinta y disponibilidad de una medida geométrica. El índice de archivo enlaza cada línea con sus valores de referencia del [ensayo original](../). La misma cara puede aparecer en varios recortes.

## Interpretación

Con la familia ausente, **52 de 56 recortes recibieron una sugerencia equivocada**. En 18 de los 56 el panel también ofreció medidas de la primera candidata. Las cuatro consultas sin respuesta eran hebreas y ninguna de las familias restantes cubría todos sus caracteres. Se obtuvieron propuestas en las 48 líneas latinas y en las 4 árabes. Las 18 primeras candidatas con medidas eran de líneas latinas.

Ninguna de las 52 propuestas tuvo un empate según el criterio de diferencia inferior a 0,00001. En 13 líneas la segunda candidata quedó a 0,01 o menos de la primera. Entre las 308 finalistas de todas las búsquedas, 32 contaron con geometría. Una sugerencia con medidas permite editar usando una cara similar. Aceptarla como identificación comprobada produciría falsos positivos.

El [resumen](resumen.json) permite comparar varios cortes hipotéticos. Cada columna de líneas cuenta como máximo una sugerencia por imagen. La última cuenta todas las caras que pasan el corte, incluso si varias corresponden a la misma imagen.

| Error de tinta máximo | Líneas correctas con la familia | Líneas con otra familia al retirarla | Caras ajenas dentro del corte |
|---:|---:|---:|---:|
| 0,01 | 22/56 | 0/56 | 0/308 |
| 0,05 | 49/56 | 0/56 | 0/308 |
| 0,12 | 56/56 | 18/56 | 32/308 |
| 0,24 | 56/56 | 44/56 | 194/308 |

El corte de 0,05 habría evitado los falsos positivos de esta serie al coste de descartar siete aciertos. El error de la mejor sustituta en 014, Nimbus Sans cursiva en lugar de DejaVu Sans oblicua para «Volar a Málaga» a 14,5 px, fue 0,06568. Una identificación correcta en 049 alcanzó 0,07707. Por tanto, ningún corte único del error relativo separa todas las identificaciones correctas de las sustituciones. El 0,12 es uno de los límites internos para ofrecer geometría, sin garantía de identidad. Esta prueba usa ocho familias originales, un catálogo reducido, líneas sintéticas y transcripciones conocidas. No calibra una probabilidad para imágenes arbitrarias, mercados de fuentes o catálogos grandes.

## Aviso del panel

El panel usa 0,05 como referencia orientativa para mostrar un aviso visual cuando la propuesta supera ese error. Todas las candidatas siguen disponibles y un valor igual o inferior a 0,05 tampoco certifica la identidad. Este aviso se eligió después de observar los resultados anteriores. Para validar el umbral de forma independiente harán falta otras imágenes y familias.

## Repetición independiente

Para recomputar los recuentos a partir del JSON incluido, ejecuta desde la raíz del proyecto `python3 -I pruebas/precision-adaptativa/fuentes/ausentes/resumir.py`. La comprobación cruza ambas listas con los nombres originales, descarta índices duplicados, verifica el orden de todas las finalistas y exige una referencia positiva correcta por recorte.

Se ejecutó en Linux x86-64 con un hilo de Rayon y el mismo juego de archivos del [experimento principal](../). Se enlazó la sonda con las bibliotecas de Recrear compiladas en modo release mediante Rust. La secuencia equivalente con Cargo usa un proyecto temporal independiente para mantener la sonda fuera de los ejecutables de producción.

```bash
prueba="$PWD/pruebas/precision-adaptativa/fuentes"
dir=$(mktemp -d)
fuentes=(/usr/share/fonts/truetype/dejavu /usr/share/fonts/opentype/urw-base35)
python3 -I "$prueba/generar.py" reserva "$dir/reserva" "${fuentes[@]}"
mkdir "$dir/src"
cp "$prueba/ausentes/medir.rs" "$dir/src/main.rs"
cat > "$dir/Cargo.toml" <<TOML
[package]
name = "verificar-ausentes"
version = "0.1.0"
edition = "2024"

[dependencies]
recrear-texto = { path = "$PWD/codigo/texto" }
recrear-nucleo = { path = "$PWD/codigo/nucleo" }
serde_json = "1"
TOML
cp codigo/texto/Cargo.lock "$dir/Cargo.lock"
RAYON_NUM_THREADS=1 cargo run --release --manifest-path "$dir/Cargo.toml" -- \
    "$dir/reserva" "$dir/reserva.json" "${fuentes[@]}"
python3 -I "$prueba/ausentes/resumir.py" "$dir/reserva.json"
```

Si se cambian los recortes o las fuentes del catálogo, hay que regenerar el control positivo de la misma serie y pasarlo mediante `--referencia`. Para otras muestras se exige que el control positivo tenga la primera candidata correcta y sin empate en todos los casos.
