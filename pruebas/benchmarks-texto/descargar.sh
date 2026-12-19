#!/bin/bash
# Descarga sólo datos (no se ejecuta nada de lo descargado). Destino efímero: /tmp/work/bench
set -u
B=https://huggingface.co/datasets
dl(){ mkdir -p "$(dirname "$2")"; [ -s "$2" ] || curl -sfL --retry 3 -o "$2.part" "$1" && mv "$2.part" "$2"; }
dl $B/bodhisattamaiti/FontAtlas-100K/resolve/main/font-text-100k-images-csv.zip /tmp/work/bench/fontatlas/font-text-100k-images-csv.zip
for f in $(python3 -I -c "
import json,urllib.request
r=json.load(urllib.request.urlopen('https://huggingface.co/api/datasets/lica-world/GDB?blobs=true'))
for x in r['siblings']:
  n=x['rfilename']; c=n.split('/')[0]
  if c.startswith(('svg-','template-','lottie-')) or c in ('typography-7','typography-8','layout-8','layout-3'): print(n)
"); do dl $B/lica-world/GDB/resolve/main/$f /tmp/work/bench/gdb/$f; done
echo hecho
