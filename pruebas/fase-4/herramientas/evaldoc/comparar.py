# Las medidas de tests/documento.js, nativas (prueba_documento) frente a la web (webout/documento), documento a documento y en total.
# Uso: python3 comparar.py DOCDIR NATIVO WEB
import sys, os, json, re
sys.path.insert(0, os.path.dirname(__file__))
from doceval_lib import norm, lev, TIPO, PAPEL
D, N, W = sys.argv[1:4]
def medir(T, A):
    L = A['lines']; rl = []
    for v in T['lineas']:
        bi, bd = -1, 1e9
        for i, q in enumerate(L):
            d = lev(norm(v['texto']), norm(q['text']))
            if d < bd: bd, bi = d, i
        q = L[bi] if bi >= 0 else None
        want = PAPEL.get(v['papel']); got = [q['role']] + [s['role'] for s in q['spans']] if q else []
        rl.append(dict(exacto=bool(q) and q['text'] == v['texto'], casi=bool(q) and bd <= max(1, 0.1 * len(v['texto'])), cer=bd / max(1, len(v['texto'])),
            fuente=bool(q) and q['fam'] == v['fuente'], papel_ok=(any(w in got for w in want) if want else None)))
    n = len(rl); pp = [x for x in rl if x['papel_ok'] is not None]
    def occ(name): return sum(len([t for t in (l.get('tramos') or []) if t[3] == name]) or (1 if l.get('var') == name else 0) for l in T['lineas'])
    campos = []
    for k, val in (T.get('datos') or {}).items():
        if occ(k) <= 0: continue
        w = next((x for x in A['vars'] if norm(x['value']) == norm(val)), None) or next((x for x in A['vars'] if norm(x['value']) in norm(val) or (norm(val) in norm(x['value']) and len(norm(x['value'])) > 4)), None)
        campos.append(bool(w))
    return dict(n=n, exactas=sum(x['exacto'] for x in rl), casi=sum(x['casi'] for x in rl), cer=sum(min(1, x['cer']) for x in rl) / n, fuente=sum(x['fuente'] for x in rl),
        pap=sum(bool(x['papel_ok']) for x in pp), npap=len(pp), campos=sum(campos), ncampos=len(campos), rel=len(A['rel']), nrel=len(T.get('relaciones') or []), tipo=int(A['type']['type'] == TIPO[T['tipo']]))
tot = {'n': {}, 'w': {}}
def add(s, M):
    for k, v in M.items(): tot[s][k] = tot[s].get(k, 0) + (v if not isinstance(v, bool) else int(v))
for f in sorted(os.listdir(D)):
    if not re.search(r'\.(png|jpe?g)$', f, re.I): continue
    b = re.sub(r'\.\w+$', '', f); T = json.load(open(os.path.join(D, b + '.json')))
    pn = os.path.join(N, b, 'resultado.json'); pw = os.path.join(W, b, 'resultado.json')
    if not os.path.exists(pn): continue
    A = json.load(open(pn)); M = medir(T, A); c = A['cambios']; nc = len(T.get('cambios') or [])
    M.update(cambios=len(c['hechos']), ncambios=nc, valida=int(c['validacion']['ok']), igual=int(A['sin_cambios_igual']), intacta=int(A['recreacion_intacta']), docs=1)
    add('n', M)
    s = f"{b:16} NATIVA tipo {'✓' if M['tipo'] else '✗'} exactas {M['exactas']}/{M['n']} casi {M['casi']} CER {M['cer']:.4f} fuente {M['fuente']} papeles {M['pap']}/{M['npap']} campos {M['campos']}/{M['ncampos']} rel {M['rel']}/{M['nrel']} cambios {M['cambios']}/{nc} válido {bool(M['valida'])} igual {bool(M['igual'])}"
    if os.path.exists(pw):
        Wr = json.load(open(pw)); m = Wr.get('medidas') or {}
        if m:
            p = m['papeles'].split('/'); cp = m['campos'].split('/'); ca = (m.get('cambios') or '0/0').split('/')
            Mw = dict(n=m['lineas'], exactas=m['exactas'], casi=m['casi'], cer=m['cer'], fuente=m['fuente'], pap=int(p[0]), npap=int(p[1]), campos=int(cp[0]), ncampos=int(cp[1]),
                rel=int(m['relaciones'].split('/')[0]), nrel=int(m['relaciones'].split('/')[1]), tipo=int(bool(m['tipo_ok'])), cambios=int(ca[0]), ncambios=int(ca[1]), valida=int(bool(m.get('valida'))),
                igual=int(bool(Wr.get('sin_cambios_igual'))), intacta=int(bool(Wr.get('recreacion_intacta'))), docs=1)
            add('w', Mw)
            s += f"\n{'':16} WEB    tipo {'✓' if Mw['tipo'] else '✗'} exactas {Mw['exactas']}/{Mw['n']} casi {Mw['casi']} CER {Mw['cer']:.4f} fuente {Mw['fuente']} papeles {Mw['pap']}/{Mw['npap']} campos {Mw['campos']}/{Mw['ncampos']} rel {Mw['rel']}/{Mw['nrel']} cambios {Mw['cambios']}/{Mw['ncambios']} válido {bool(Mw['valida'])} igual {bool(Mw['igual'])}"
    print(s)
for s, nom in (('n', 'NATIVA'), ('w', 'WEB')):
    t = tot[s]
    if not t: continue
    print(f"TOTAL {nom} {t['docs']} docs: tipo {t['tipo']} exactas {t['exactas']}/{t['n']} casi {t['casi']} CER medio {t['cer']/t['docs']:.4f} fuente {t['fuente']} papeles {t['pap']}/{t['npap']} campos {t['campos']}/{t['ncampos']} rel {t['rel']}/{t['nrel']} cambios {t['cambios']}/{t['ncambios']} válidos {t['valida']} igual {t['igual']} intacta {t['intacta']}")
