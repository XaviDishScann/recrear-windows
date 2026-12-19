import sys, os, json, re
sys.path.insert(0, '/tmp/work/evaldoc')
from doceval_lib import norm, lev, PAPEL
D, N, W = sys.argv[1:4]
for f in sorted(os.listdir(D)):
    if not re.search(r'\.(png|jpe?g)$', f, re.I): continue
    b = re.sub(r'\.\w+$', '', f); T = json.load(open(os.path.join(D, b + '.json'))); pn = os.path.join(N, b, 'resultado.json')
    if not os.path.exists(pn): continue
    L = json.load(open(pn))['lines']; WL = json.load(open(os.path.join(W, b, 'resultado.json')))['lineas']
    for i, v in enumerate(T['lineas']):
        q = min(L, key=lambda q: lev(norm(v['texto']), norm(q['text'])))
        want = PAPEL.get(v['papel']); got = [q['role']] + [s['role'] for s in q['spans']]
        pap = (any(w in got for w in want)) if want else None
        w = next((x for x in WL if x['texto'] == v['texto']), None)
        if not w: continue
        if (w['exacto'] and q['text'] != v['texto']) or (w.get('papel_ok') and pap is False):
            print(f"{b:16} {v['texto']!r:42} nat {q['text']!r:42} web {w['leido']!r} papel {v['papel']} nat {got} web {w['papel_det']}")
