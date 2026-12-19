import json,sys
sys.path.insert(0,'/tmp/work/evaldoc')
from doceval_lib import norm, lev
d=sys.argv[1]; T=json.load(open(f'/tmp/src/Recrear/tests/corpus/documentos/{d}.json'))
for v in sys.argv[2:]:
    try: L=json.load(open(f'/tmp/work/dbg/{v}/{d}.jpg.json'))['rows']
    except Exception as e: print(v,'sin datos'); continue
    ok=0; okw=0
    for t in T['lineas']:
        q=min(L,key=lambda q: lev(norm(t['texto']),norm(q['text'])))
        ok+= q['fam']==t['fuente']; okw+= q['fam']==t['fuente'] and q['wt']==t['peso']
    print(f"{v:22} familia {ok}/{len(T['lineas'])}  familia+grosor {okw}")
