#!/bin/bash
# bis.sh COMMIT: compila sonda_detect en ese commit y mide la carta
c=$1; cd /tmp/work/bis && git checkout -q -f $c || exit 1
cd codigo/texto && PKG_CONFIG_PATH=/tmp/work/pc555/ CARGO_TARGET_DIR=/tmp/work/target_app nice cargo build --offline -j1 --release --bin sonda_detect > /tmp/work/bis_$c.build 2>&1 || { echo "build fallo $c"; exit 1; }
cp /tmp/work/target_app/release/sonda_detect /tmp/work/sonda_bis_$c
mkdir -p /tmp/work/dbg/bis_$c
cd /tmp/work && FIT=1 RECREAR_CPU_BASICA=1 OMP_THREAD_LIMIT=1 DOC=/tmp/w/fs SALIDA=/tmp/work/dbg/bis_$c ./sonda_bis_$c ocrx /tmp/src/Recrear/tests/corpus/documentos/carta_3_016.jpg > /tmp/work/dbg/bis_$c.log 2>&1
python3 -I /tmp/work/dbg/fam.py carta_3_016 bis_$c
