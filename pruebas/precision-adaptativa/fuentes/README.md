# Grosor y espaciado medidos en la comparación local

El panel compara un recorte y su transcripción con las caras disponibles en el equipo. La fuente de referencia figura en el catálogo, junto a las demás. La [prueba](../../../codigo/texto/src/contraste/prueba_precision.rs) entrega al motor la imagen y la transcripción. Reserva la familia, el peso OS/2, la cursiva y las medidas originales para puntuar la primera sugerencia. Un empate con diferencia inferior a 0,00001 cuenta como fallo de identificación.

La [medición](../../../codigo/texto/src/contraste/medida.rs) separa la distancia extra entre letras de la que se aplica entre palabras. El ajuste anterior asignaba toda la diferencia al cuerpo y a las letras cuando la línea tenía un único espacio. Ahora se calcula cuánto cambia la posición de cada grupo de glifos según su avance y los espacios que tiene a la izquierda en el orden visual. Se prueban separaciones positivas y negativas, se redibuja y se ajustan centro, ancho, cuerpo y separación de palabras. Las marcas de un mismo grupo comparten posición. Solo se acepta el cambio si reduce el error cuadrático en más del 10 % y el residuo queda por debajo del 18 % de la energía de la tinta observada.

La clasificación sigue usando el error relativo original, que permite comparar caras con el mismo criterio en las dos muestras. Al combinar líneas se conserva la geometría de la primera. El peso es el de la cara elegida del catálogo. La estimación no interpola el eje de peso de una fuente variable. El editor recibe el cuerpo en píxeles, el interletraje en milésimas del cuerpo y la separación suplementaria de palabras en píxeles.

El refinamiento adicional se limita a un único espacio ASCII y a recortes de hasta 500.000 píxeles. Se conserva la geometría del ajuste general si su error relativo no supera 0,12 y los parámetros son observables. Con menos de tres caracteres alfanuméricos, menos de tres grupos visibles o una distribución como «A B C» que impide separar ambos espaciados, no se ofrece una medida. Una coincidencia de nombre sin geometría utilizable puede seguir en la lista.

## Muestras externas

El [generador](generar.py) emplea Pillow y RAQM a 16× y reduce por promedio de área. El motor de comparación utiliza contornos de HarfRust y Skia. El generador incluye kerning por prefijos en el texto latino y compone las palabras árabes completas con interletraje natural para conservar sus uniones. Las líneas hebreas no llevan marcas ni mezclas de direcciones. No se suministran archivos de fuentes.

- **Ajuste** incluye 24 líneas latinas y 8 de derecha a izquierda. Usa los pesos 400 y 700, con ocho líneas inclinadas.
- **Reserva** incluye 48 líneas latinas con otras caras, textos y geometrías y 8 líneas de derecha a izquierda con otros textos y geometrías. Incluye seis de peso 300, veintiocho de 400 y veintidós de 700. Dieciocho son inclinadas.
- Ambas series utilizan un catálogo de 15 familias locales. Los tamaños van de 14,5 a 44,125 px. El interletraje adicional va de −0,6875 a +1,0625 px por carácter y el espacio de palabra adicional de −1,25 a +2,625 px.

## Resultados

El acierto conjunto exige familia, peso y cursiva exactos además de tres tolerancias de error absoluto. Se admite hasta 0,25 px de cuerpo, 0,10 px de interletraje y 0,125 px de espacio adicional por palabra. El último solo se evalúa cuando hay espacios. Un caso sin medida cuenta como fallo del criterio conjunto. Los errores medios, medianas, percentiles 95 y máximos del [resumen](resumen.json) se calculan únicamente sobre los casos medidos.

| Serie | Familia, peso y cursiva | Cuerpo | Interletraje | Espacio de palabra | Todos los criterios |
|---|---:|---:|---:|---:|---:|
| [Ajuste anterior](base-ajuste.json) | 32/32 | 27/32 | 13/32 | 6/26 | 12/32 |
| [Ajuste actual](medida-ajuste.json) | 32/32 | 32/32 | 32/32 | 26/26 | 32/32 |
| [Reserva anterior](base-reserva.json) | 56/56 | 43/56 | 22/56 | 15/48 | 19/56 |
| [Reserva actual](medida-reserva.json) | 56/56 | 53/56 | 51/56 | 47/48 | 51/56 |

| Error absoluto en la reserva | Media anterior | Media actual | Máximo actual |
|---|---:|---:|---:|
| Cuerpo | 0,17068 px | 0,11547 px | 0,85541 px |
| Interletraje | 0,18261 px | 0,06205 px | 0,43508 px |
| Espacio de palabra | 1,24124 px | 0,02490 px | 0,16583 px |

En las 40 líneas de reserva con dos palabras se pasó de 5 a 37 aciertos conjuntos. Las ocho líneas de derecha a izquierda de reserva pasaron de 0 a 8. En la reserva se conservaron cinco fallos. Los casos 004, 005 y 010 se desviaron entre 0,124 y 0,149 px por letra. En los casos 026 y 044 de 14,5 px, el mayor error de cuerpo llegó a 0,85541 px y el de interletraje a 0,43508 px. Son cifras de líneas sintéticas de alto contraste con la cara correcta disponible. No estiman la probabilidad de identificar una fuente ausente ni de recuperar texto borroso, perspectiva, deformaciones o kerning manual.

Los 88 resultados conservaron el nombre, peso, cursiva y error de clasificación. En las 28 líneas con cero o dos espacios todos los valores de geometría permanecieron idénticos. De las ocho líneas de dos palabras sin separación adicional, siete conservaron un cero exacto. En la octava, 028 de reserva, la separación estimada fue +0,0293 px. El error de cuerpo bajó de 0,2915 a 0,0366 px y el de interletraje de 0,1108 a 0,0183 px.

## Reproducción

Se ejecutó en Linux x86-64 con Python, Pillow 13.0.0, fontTools 4.61.1, FreeType 2.14.3, RAQM 0.11.0, FriBidi 1.0.16 y HarfBuzz 14.5.0. El módulo y la prueba se enlazaron mediante Rust con las dependencias compiladas del proyecto, con un hilo de Rayon. Desde la raíz se puede ejecutar la prueba integrada con Cargo. Las carpetas de imágenes y los archivos de resultados se crean una sola vez. La variable de referencia se evalúa exclusivamente al compilar las pruebas.

```bash
dir=$(mktemp -d)
prueba=pruebas/precision-adaptativa/fuentes
fuentes=(/usr/share/fonts/truetype/dejavu /usr/share/fonts/opentype/urw-base35)
export RECREAR_DIRECTORIOS_ESPACIADO="${fuentes[0]}:${fuentes[1]}"
export RAYON_NUM_THREADS=1
motor=(cargo test --release --locked --manifest-path codigo/texto/Cargo.toml --lib precision_tipografica -- --ignored --test-threads=1)
unset RECREAR_SIN_WS RECREAR_BASE_ESPACIADO
for serie in ajuste reserva; do
    export RECREAR_MUESTRA_ESPACIADO="$dir/$serie"
    python3 -I "$prueba/generar.py" "$serie" "$dir/$serie" "${fuentes[@]}"
    RECREAR_BASE_ESPACIADO=1 RECREAR_INFORME_ESPACIADO="$dir/base-$serie.json" "${motor[@]}"
    RECREAR_INFORME_ESPACIADO="$dir/medida-$serie.json" "${motor[@]}"
done
python3 -I "$prueba/resumir.py" "$dir" > "$dir/resumen.json"
```

Para recalcular los resultados ya publicados basta con ejecutar `python3 -I pruebas/precision-adaptativa/fuentes/resumir.py pruebas/precision-adaptativa/fuentes`. El programa también acepta la ruta de un único informe.

## Probar una cara local

El generador admite una cara propia TTF, OTF o TTC que puedan abrir las dos bibliotecas. El siguiente ejemplo elige la tercera cara de una colección. Sustituye la carpeta y el nombre por los de una fuente de la que dispongas. El índice inicial es cero. En Windows se usa punto y coma para separar directorios en la variable de entorno. Las imágenes, fuentes privadas e informes que identifiquen dichas fuentes pueden permanecer en el equipo.

```bash
export RECREAR_DIRECTORIOS_ESPACIADO=/usr/share/fonts/opentype/noto
export RECREAR_MUESTRA_ESPACIADO="$dir/local"
python3 -I "$prueba/generar.py" local "$dir/local" "$RECREAR_DIRECTORIOS_ESPACIADO" \
    --archivo NotoSansCJK-Regular.ttc --indice 2 --texto 文本编辑器 --cuerpo 32
RECREAR_INFORME_ESPACIADO="$dir/local.json" "${motor[@]}"
python3 -I "$prueba/resumir.py" "$dir/local.json"
```

El modo natural compone toda la línea con RAQM. Para texto latino sencillo se admiten, por ejemplo, `--escritura latino --espaciado 0.375 --espacios 1.25`. Las medidas de referencia se expresan en múltiplos de 1/16 px. El modo hebreo con espaciado personalizado presupone una línea íntegramente hebrea sin marcas. En árabe se conserva la unión de las letras y se permite variar la separación entre palabras. Para escrituras mixtas o con reglas de composición distintas puede usarse un renderizador externo que genere los recortes e indique sus valores originales en `muestra.json`, siguiendo el formato de [la prueba](../../../codigo/texto/src/contraste/prueba_precision.rs).
