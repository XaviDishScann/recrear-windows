#!/bin/bash
# Imágenes de ≥ 100 000 px: «Recrear» de main contra CPU y GPU de la rama, y cada comparación por partes. Reanudable.
B=/home/claude/base-target/release/zz_solo_exacta
G=/home/claude/recrear-windows/codigo/gpu/target/release/comprobar_corpus
D=/home/claude/w/grande
export RECREAR_GPU_SOFTWARE=1 RECREAR_GPU_MIN_PX=0
i=0
while IFS=$'\t' read -r n s p; do
  i=$((i+1)); [ $i -lt ${DESDE:-335} ] && continue
  k=$(printf "%04d" $i); [ -f "$D/$k.hecho" ] && continue
  timeout 2400 prlimit --as=12000000000 $B "$p" > $D/$k.base.json 2>$D/$k.base.err; eb=$?
  timeout 2400 prlimit --as=12000000000 $G "$p" > $D/$k.gpu.json 2>$D/$k.gpu.err; eg=$?
  printf "%s\t%s\t%s\t%s\t%s\t%s\n" "$k" "$s" "$n" "$eb" "$eg" "$p" >> $D/resumen.tsv
  touch $D/$k.hecho
done < /home/claude/w/lista.tsv
echo FIN >> $D/resumen.tsv
