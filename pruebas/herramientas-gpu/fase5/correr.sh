#!/bin/bash
# Para cada imagen: recrear_pm de main (CPU, validado) y recrear_pm_gpu (comparaciones en la GPU). Reanudable.
B=/home/claude/base-target/release/recrear_pm
G=/home/claude/recrear-windows/codigo/gpu/target/release/recrear_pm_gpu
D=/home/claude/w/corpus
export RECREAR_GPU_SOFTWARE=1 RECREAR_GPU_MIN_PX=0
i=0
while IFS=$'\t' read -r n s p; do
  i=$((i+1)); k=$(printf "%04d" $i)
  [ -f "$D/$k.hecho" ] && continue
  timeout ${TOPE:-1800} $B "$p" $D/$k.base.svg > $D/$k.base.json 2>$D/$k.base.err; eb=$?
  timeout ${TOPE:-1800} $G "$p" $D/$k.gpu.svg > $D/$k.gpu.json 2>$D/$k.gpu.err; eg=$?
  sb=$(sha256sum < $D/$k.base.svg 2>/dev/null | cut -c1-64); sg=$(sha256sum < $D/$k.gpu.svg 2>/dev/null | cut -c1-64)
  printf "%s\t%s\t%s\t%s\t%s\t%s\t%s\n" "$k" "$s" "$n" "$eb" "$eg" "$([ -n "$sb" ] && [ "$sb" = "$sg" ] && echo igual || echo DISTINTO)" "$p" >> $D/resumen.tsv
  rm -f $D/$k.base.svg $D/$k.gpu.svg
  touch $D/$k.hecho
done < /home/claude/w/lista.tsv
echo FIN >> $D/resumen.tsv
