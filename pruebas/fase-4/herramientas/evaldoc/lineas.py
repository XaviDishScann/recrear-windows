# Mide unas líneas leídas contra la verdad, como tests/documento.js: exactas, casi, CER (cada línea verdadera con la leída más parecida)
import json, sys, unicodedata, re, os
def norm(s):
    s = unicodedata.normalize('NFD', str(s).lower()); s = ''.join(c for c in s if unicodedata.category(c)[0] != 'M')
    return re.sub(r'\s+', ' ', s).strip()
def lev(a, b):
    if not a: return len(b)
    if not b: return len(a)
    prev = list(range(len(b) + 1))
    for i in range(1, len(a) + 1):
        cur = [i]
        for j in range(1, len(b) + 1): cur.append(min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + (a[i - 1] != b[j - 1])))
        prev = cur
    return prev[-1]
def medir(verdad, leidas, meta=None):
    out = []
    for v in verdad['lineas']:
        nv = norm(v['texto']); bd, bi = 1e9, -1
        for i, q in enumerate(leidas):
            d = lev(nv, norm(q))
            if d < bd: bd, bi = d, i
        q = leidas[bi] if bi >= 0 else None
        m = meta[bi] if meta and bi >= 0 else {}
        out.append(dict(exacto=q == v['texto'], casi=q is not None and bd <= max(1, 0.1 * len(v['texto'])), cer=min(1, bd / max(1, len(v['texto']))), v=v['texto'], q=q,
            fuente=m.get('fam') == v.get('fuente').replace(' ', '_') if m else False, peso=m.get('wt') == str(v.get('peso')) if m else False, fam=m.get('fam'), vf=v.get('fuente')))
    n = len(out)
    return dict(n=n, exactas=sum(o['exacto'] for o in out), casi=sum(o['casi'] for o in out), cer=round(sum(o['cer'] for o in out) / n, 4), fuente=sum(o['fuente'] for o in out), det=out)
if __name__ == '__main__':
    D, T = sys.argv[1], sys.argv[2]
    tot = [0, 0, 0, 0.0, 0]
    for f in sorted(os.listdir(D)):
        if not f.endswith('.json'): continue
        b = f[:-5]; img = [x for x in os.listdir(D) if x.startswith(b + '.') and not x.endswith('.json')][0]
        p = os.path.join(T, img + '.txt')
        if not os.path.exists(p): continue
        LL = [l.rstrip('\n').split(' | ', 1) for l in open(p) if ' | ' in l]
        L = [x[1] for x in LL]; meta = [dict(kv.split('=', 1) for kv in x[0].split() if '=' in kv) for x in LL]
        m = medir(json.load(open(os.path.join(D, f))), L, meta)
        tot[0] += m['n']; tot[1] += m['exactas']; tot[2] += m['casi']; tot[3] += m['cer'] * m['n']; tot[4] += m['fuente']
        print(f"{img:24s} exactas {m['exactas']}/{m['n']} casi {m['casi']} CER {m['cer']} fuente {m['fuente']}")
        if '-v' in sys.argv:
            for o in m['det']:
                if not o['exacto']: print('    V:', o['v'], '\n    L:', o['q'])
                if '-f' in sys.argv and not o['fuente']: print('    F:', o['vf'], '→', o['fam'], '|', o['v'])
    print(f"TOTAL exactas {tot[1]}/{tot[0]} casi {tot[2]} CER {tot[3]/max(1,tot[0]):.4f} fuente {tot[4]}")
