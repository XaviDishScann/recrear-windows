#!/bin/bash
# un archivo por proceso, con tope de 20 s: si UTIF.js no termina, la página se colgaría
f="$1"
r=$(NODE_PATH=/home/claude/w/fmt/node_modules timeout ${TOPE:-20} node /home/claude/w/fmt/utif.js "$f" 2>/dev/null)
if [ -z "$r" ]; then python3 -c "import json,sys; print(json.dumps({'p':sys.argv[1],'tiff':'colgado'}))" "$f"; else echo "$r"; fi
