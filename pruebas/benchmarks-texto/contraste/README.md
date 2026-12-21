# Identificar la fuente con dos líneas

La [sonda de contraste](../../../codigo/texto/src/bin/prueba_contraste.rs) usa las funciones del panel del Estudio. Recibe dos recortes diferentes, cada uno con su transcripción conocida. La familia, el peso y la cursiva sirven para puntuar al final. Cada par usa la misma cara a 32 y 37 px con frases distintas. Se mide la primera sugerencia de A, de B y de ambas líneas. Si el error de las dos mejores difiere en menos de 0,00001, se considera un empate y cuenta como fallo. Una búsqueda sin resultado también cuenta como fallo.

## Resultado en Linux x86-64 · 21 de diciembre de 2026

| Muestra | A | B | A y B | Empates en A |
|---|---:|---:|---:|---:|
| [19 escrituras, cuatro pares por escritura](multilingue.json) | 76/76 | 76/76 | 76/76 | 0 |
| [Han, hangul y kana antes de conservar los empates](cjk-previo.json) | 2/12 | 12/12 | 10/12 | 10 |
| [Mismos recortes, con todos los finalistas empatados](cjk.json) | 2/12 | 12/12 | 12/12 | 10 |

Se exige nombre de familia, peso y cursiva correctos a la vez. La primera colección tenía 423 entradas sin eliminar duplicados y la segunda 15 familias Noto CJK. La frase B de la segunda colección fue «骨直令返海邊 Wi1». Esa línea ya bastaba por sí sola. Antes se podían perder soluciones válidas al cortar la lista de candidatos de A a seis. El resultado de las dos líneas mejoró al conservar los empatados. La muestra CJK se usó en el desarrollo de este cambio.

La identificación requiere glifos que distingan las familias. No mide OCR, fuentes ausentes ni fotografías. La [prueba de exclusión de la familia real](../abierto/) registra alternativas que pueden engañar incluso con caracteres adicionales. Los nombres de las fuentes públicas figuran en los JSON de contraste. Si se usan colecciones propias, los informes, muestras y catálogos deben permanecer en el equipo local.

## Repetición

Desde la raíz del proyecto con los [requisitos del generador](../abierto/) y RECREAR_FUENTES apuntando al catálogo de Recrear. Los archivos de salida deben ser nuevos. La selección cambia si varían las fuentes instaladas.

```bash
dir=$(mktemp -d)
abierto=pruebas/benchmarks-texto/abierto
motor=(cargo run --locked --release --manifest-path codigo/texto/Cargo.toml --bin prueba_contraste --)
multi=(--carpeta /usr/share/fonts/truetype/dejavu --carpeta /usr/share/fonts/truetype/noto --carpeta /usr/share/fonts/opentype/urw-base35 --catalogo "$RECREAR_FUENTES")
noto=(--carpeta /usr/share/fonts/opentype/noto)
python3 -I "$abierto/generar.py" "$dir/A" "${multi[@]}"
python3 "$abierto/segunda.py" "$dir/A" "$dir/B" "${multi[@]}"
"${motor[@]}" "$dir/A" "$dir/B" "$dir/multilingue.json" "${multi[@]}"
python3 -I "$abierto/generar.py" "$dir/C" "${noto[@]}" --escritura Hani --escritura Hang --escritura Kana
python3 "$abierto/segunda.py" "$dir/C" "$dir/D" "${noto[@]}"
"${motor[@]}" "$dir/C" "$dir/D" "$dir/cjk.json" "${noto[@]}"
```
