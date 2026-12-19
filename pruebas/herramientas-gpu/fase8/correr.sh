#!/bin/bash
# uso: correr.sh carpeta -> web.jsonl y rs.jsonl
D=$1; ls $D/* > /tmp/lista_lot.txt
xargs -a /tmp/lista_lot.txt -d '\n' timeout 600 node /home/claude/w/lot/lot.js > $D.web.jsonl 2>$D.web.err
: > $D.rs.jsonl
while read f; do n=$(basename "$f" | sed 's/^[0-9]*__//'); r=$(timeout 60 /home/claude/recrear-windows/codigo/lotes/target/release/sonda_lotes "$f" "$n" 2>/dev/null); [ -n "$r" ] && echo "$r" >> $D.rs.jsonl || python3 -c "import json,sys; print(json.dumps({'p':sys.argv[1],'r':{'err':'RS_CAIDO'}}))" "$f" >> $D.rs.jsonl; done < /tmp/lista_lot.txt
