import sys, os, json, re
sys.path.insert(0, '/tmp/work/evaldoc')
from doceval_lib import norm, lev, PAPEL
D, N = sys.argv[1:3]
for f in sorted(os.listdir(D)):
    if not re.search(r'\.(png|jpe?g)$', f, re.I): continue
    b = re.sub(r'\.\w+$', '', f); T = json.load(open(os.path.join(D, b + '.json'))); pn = os.path.join(N, b, 'resultado.json')
    if not os.path.exists(pn): continue
    L = json.load(open(pn))['lines']
    for v in T['lineas']:
        q = min(L, key=lambda q: lev(norm(v['texto']), norm(q['text'])))
        want = PAPEL.get(v['papel']); got = [q['role']] + [s['role'] for s in q['spans']]
        pap = (any(w in got for w in want)) if want else True
        if q['text'] != v['texto'] or not pap: print(f"{b:16} {v['texto']!r:45} {q['text']!r:45} papel {v['papel']}->{got} {'' if pap else 'MAL'}")
