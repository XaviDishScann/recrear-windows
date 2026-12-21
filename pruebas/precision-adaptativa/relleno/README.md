# Borrar una zona sin alterar el exterior

El [editor](../../../codigo/estudio/src/escena.rs) recibe los píxeles ya ocultos. Se conserva una copia limpia fuera de la escena para medir el resultado después de borrar y repintar. Las piezas siguen siendo seleccionables, con deshacer y rehacer. Ningún ensayo entrega al motor la imagen limpia, la clase de fondo ni la fórmula que la generó.

## Cambios de algoritmo

1. **Motivos periódicos.** Si las reglas de corto alcance fallan, se prueban períodos de 13 a 32 píxeles. Se exigen tres ciclos completos visibles por cada lado, fase coherente al atravesar la zona y coincidencia exacta en el marco. Se extiende el contexto hasta 96 píxeles en el eje evaluado. Si los dos ejes predicen colores contradictorios, se descarta la propuesta. La [regularidad por traslación](https://www.microsoft.com/en-us/research/publication/image-completion-using-planar-structure-guidance/) tiene antecedentes en el trabajo de Huang y colaboradores. Aquí la comprobación se limita a los ejes de la imagen y exige error cero.
2. **Rampas cuantizadas.** En un marco simétrico se estiman planos por canal. Para cada denominador entero de 1 a 32, cada nivel observado acota el término independiente mediante un intervalo. Se acepta el ajuste cuando todos los intervalos se cortan en un único entero y se reproduce también el resto del marco. Si falla, se ensaya un degradado radial. Sus dos ejes de simetría deben coincidir en lados opuestos. Se permiten centros a medio píxel. Se estima la pendiente de cada componente con respecto a la distancia al centro y se exige igualdad RGB en todo el marco. El [ajuste](../../../codigo/estudio/src/escena/continuidad/gradientes.rs) limita el marco a 1.024 píxeles por dimensión y el conjunto de piezas a 256 colores.
3. **Conservación del tinte.** Con MI-GAN se comprueba si todos los colores visibles de la ventana forman una recta en el espacio RGB. Se exigen al menos 32 niveles distintos. Las predicciones se proyectan sobre esa recta y se redondean al tono discreto más próximo dentro del intervalo visible. [Un solo color discordante](../../../codigo/estudio/src/escena/gama.rs) hace que se vuelva a la cuantización habitual.

Estas comprobaciones son condiciones de aceptación sobre la información disponible. No demuestran qué había detrás de la oclusión. Un motivo oculto sin continuidad exterior no se puede deducir de forma unívoca.

## Resultados del 21 de diciembre de 2026

La versión de comparación es `7fc873b`. Las dos configuraciones permiten que el editor use la regla geométrica antes de recurrir al motor indicado. «Con MI-GAN» significa que se comprobó la disponibilidad real de la red. El MAE es el error absoluto medio por canal RGB, en niveles de 0 a 255. Se exige RGBA idéntico para considerar un píxel exacto. Todos los recuentos se hacen dentro de la máscara y se comprueba por separado el exterior.

| Panel | Configuración | Píxeles exactos, antes → después | Hasta ±8 en cada canal, antes → después | MAE, antes → después |
|---|---|---:|---:|---:|
| Diez fondos difíciles | Sin MI-GAN | 25.639 → 29.859 de 42.160 | 69,18 → 74,89 % | 8,715 → 7,263 |
| Diez fondos difíciles | Con MI-GAN | 21.144 → 29.600 de 42.160 | 60,41 → 77,40 % | 12,659 → 6,599 |
| Reserva de 24 zonas | Sin MI-GAN | 37.661 → 57.911 de 84.180 | 70,04 → 82,36 % | 10,714 → 7,537 |
| Reserva de 24 zonas | Con MI-GAN | 17.487 → 56.802 de 84.180 | 44,79 → 87,27 % | 15,414 → 3,293 |

El [panel de diez fondos](../../relleno-dificil/) se utilizó durante el desarrollo. Los nuevos aciertos exactos de zonas completas son el radial y las bandas de fase variable. En este panel, las siete zonas estructuradas quedaron idénticas a la referencia. Se conservaron los 326.480 píxeles exteriores por configuración.

La [reserva de 24 zonas](../../../codigo/estudio/tests/relleno_reserva.rs) se fijó antes de programar los cambios de geometría. Se usó su parte de ruido en la exploración posterior del tinte. Huella SHA-256 de la prueba con finales LF, `07fe7ac7b52ccddef664ac3ce6177bfb725e168439a648e351a068ac9c54b267`.

- En los 16 motivos estructurados, 56.120 de 56.120 píxeles coinciden en ambas configuraciones. Algunas rampas ya quedaban exactas.
- En cuatro zonas con grano sintético, con la red activa, 3 → 446 de 14.030 píxeles exactos. El error medio bajó de 8,208 a 8,058. Con la red desactivada se mantienen 407 de 14.030. La intensidad del grano individual sigue siendo impredecible.
- En los cuatro recortes naturales procedentes de dos PNG y dos JPEG, los resultados se mantuvieron. Con MI-GAN fueron 236 de 14.030 píxeles exactos y MAE 11,701. Sin MI-GAN fueron 1.384 de 14.030 y MAE 34,489. El color exacto y el error medio llevan a conclusiones diferentes si se consideran por separado.
- Se conservaron los 1.318.956 píxeles exteriores por configuración.

La [segunda serie de ocho casos](../../../codigo/estudio/tests/relleno_tinta.rs) se fijó después de implementar la proyección del tinte. Se toman cuatro recortes distintos, se calcula la luminancia y se genera una versión en gris y otra con una rampa de dos tintas. Los píxeles de esas rampas se evalúan sin recomprimir. «Fuera de gama» cuenta predicciones que rompen la relación entre los canales de la tinta de referencia. La métrica se calcula únicamente en esta serie.

La versión inicial exigía observar el 90 % de los niveles enteros entre extremos. Esta restricción excluía seis de los ocho recortes por su distribución de tonos, aunque todos los colores estuvieran sobre la misma recta RGB. Por ello se repitió la serie con el criterio de 32 niveles distintos y colinealidad exacta, sin exigir continuidad del histograma. La serie se considera de desarrollo. La segunda versión mejoró cada uno de los ocho casos frente a la base en las cuatro medidas.

| Ocho tintados con MI-GAN | Exactos sobre 27.560 | Hasta ±8 | MAE | Píxeles fuera de la gama |
|---|---:|---:|---:|---:|
| Base | 363 | 46,53 % | 15,478 | 21.999 |
| Con ocupación mínima del 90 % | 556 | 51,62 % | 14,534 | 15.997 |
| Con 32 tonos y colinealidad | 1.386 | 55,21 % | 13,584 | 0 |

La proyección conserva la relación entre canales. El tono individual siguió siendo incorrecto en 26.174 píxeles. Al eliminar el filtro de ocupación se comprobó por separado que la aceptación o el descarte de la gama de los fondos difíciles y de reserva que llegan al modelo no cambiaba. Se conservan las mediciones de esos dos paneles.

## Verificación y reproducción

El [registro por caso](resultados.tsv) reúne los resultados. Desde la raíz se puede ejecutar el verificador sin instalar paquetes adicionales de Python.

```bash
F=pruebas/precision-adaptativa/relleno
python3 -I "$F/verificar.py"
python3 -I "$F/test_verificar.py"
```

Las mediciones se hicieron con Rust 1.100.1, Linux x86-64, optimización 2, un trabajador de Rayon y dependencias compiladas en modo release. Se enlazaron las dos variantes del Estudio con las mismas bibliotecas de `7fc873b` y se mantuvo su lienzo para aislar el relleno de los cambios simultáneos de texto. Se reutilizaron los recuentos del [panel de partida](../../relleno-dificil/resultados.tsv) de esa revisión. Una ejecución con el resto de la aplicación actual mide la integración y puede presentar diferencias de versión o plataforma.

Para volver a medir con Cargo, preparar los modelos e indicar su directorio en `RECREAR_MODELOS`. Crear una copia de la base y copiar solo las dos pruebas nuevas en su carpeta de pruebas. Ejemplo para Bash, sin modificar los originales.

```bash
raiz=$(pwd)
d=$(mktemp -d)
git worktree add --detach "$d/base" 7fc873b
cp codigo/estudio/tests/relleno_{reserva,tinta}.rs "$d/base/codigo/estudio/tests/"
export RAYON_NUM_THREADS=1 RECREAR_CPU_BASICA=1
export CARGO_PROFILE_RELEASE_OPT_LEVEL=2 CARGO_PROFILE_RELEASE_LTO=false
for version in base candidata; do
    src="$raiz"
    if [ "$version" = base ]; then src="$d/base"; fi
    salida="$d/logs-$version"
    mkdir -p "$salida"
    prueba=(cargo test --manifest-path "$src/codigo/estudio/Cargo.toml" --locked --release)
    for v in 1 0; do
        export RECREAR_SIN_RELLENO_NN=$v
        "${prueba[@]}" --test relleno_reserva -- --ignored --nocapture > "$salida/r$v"
        if [ "$version" = candidata ]; then
            "${prueba[@]}" --test relleno_dificil -- --exact zonas_dificiles --ignored --nocapture > "$salida/d$v"
        fi
    done
    RECREAR_SIN_RELLENO_NN=0 "${prueba[@]}" --test relleno_tinta -- --ignored --nocapture > "$salida/t0"
done
python3 -I pruebas/precision-adaptativa/relleno/verificar.py --logs "$d/logs-base" "$d/logs-candidata" --guardar "$d/nueva.tsv"
```
