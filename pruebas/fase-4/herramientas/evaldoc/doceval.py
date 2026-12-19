# Las medidas de tests/documento.js (líneas, fuente, papeles, campos, relaciones, tipo) sobre los .an.json nativos.
# Uso: python3 doceval.py DOCDIR ANDIR [-v]
import sys, os, json, unicodedata, re
D, A = sys.argv[1], sys.argv[2]; V = '-v' in sys.argv
def norm(s): s = unicodedata.normalize('NFD', str(s)); s = ''.join(c for c in s if not unicodedata.category(c).startswith('M')); return re.sub(r'\s+', ' ', s.lower()).strip()
def lev(a, b):
    m, n = len(a), len(b)
    if not m: return n
    if not n: return m
    prev = list(range(n + 1))
    for i in range(1, m + 1):
        cur = [i] + [0] * n
        for j in range(1, n + 1): cur[j] = min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + (0 if a[i - 1] == b[j - 1] else 1))
        prev = cur
    return prev[n]
TIPO = {'tarjeta': 'tarjeta', 'carta': 'carta', 'cv': 'curriculum', 'curriculum': 'curriculum', 'factura': 'factura', 'certificado': 'certificado', 'formulario': 'formulario', 'contrato': 'contrato'}
PAPEL = {'person_name': ['person_name', 'signature'], 'job_title': ['job_title'], 'organization': ['organization', 'customer'], 'email': ['email'], 'phone': ['phone'], 'url': ['url'], 'address': ['address'], 'date': ['date', 'due_date', 'year_range'],
  'amount': ['amount', 'amount_subtotal', 'amount_tax', 'amount_total'], 'heading': ['heading'], 'parrafo': ['paragraph'], 'salutation': ['salutation'], 'closing': ['closing'], 'subject': ['subject'], 'doc_number': ['doc_number'], 'tax_id': ['tax_id'], 'iban': ['iban'], 'quantity': ['quantity', 'value'], 'label': ['label', 'label_value']}
tot = {}
def add(k, v): tot[k] = tot.get(k, 0) + v
for f in sorted(os.listdir(D)):
    if not re.search(r'\.(png|jpe?g)$', f, re.I): continue
    p = os.path.join(A, f + '.an.json')
    if not os.path.exists(p): continue
    T = json.load(open(os.path.join(D, re.sub(r'\.\w+$', '', f) + '.json'))); An = json.load(open(p)); L = An['lines']
    rl = []
    for v in T['lineas']:
        bi, bd = -1, 1e9
        for i, q in enumerate(L):
            d = lev(norm(v['texto']), norm(q['text']))
            if d < bd: bd, bi = d, i
        q = L[bi] if bi >= 0 else None
        want = PAPEL.get(v['papel']); got = [q['role']] + [s['role'] for s in q['spans']] if q else []
        rl.append(dict(texto=v['texto'], papel=v['papel'], leido=q and q['text'], exacto=bool(q) and q['text'] == v['texto'], casi=bool(q) and bd <= max(1, 0.1 * len(v['texto'])), cer=bd / max(1, len(v['texto'])),
            fuente=bool(q) and q['fam'] == v['fuente'], papel_ok=(any(w in got for w in want) if want else None), got=got, fam=q and q['fam'], vf=v['fuente']))
    n = len(rl); pp = [x for x in rl if x['papel_ok'] is not None]
    def occ(name): return sum(len([t for t in (l.get('tramos') or []) if t[3] == name]) or (1 if l.get('var') == name else 0) for l in T['lineas'])
    vars_ = An['vars']; campos = []
    for k, val in (T.get('datos') or {}).items():
        if occ(k) <= 0: continue
        w = next((x for x in vars_ if norm(x['value']) == norm(val)), None) or next((x for x in vars_ if norm(x['value']) in norm(val) or (norm(val) in norm(x['value']) and len(norm(x['value'])) > 4)), None)
        campos.append((k, val, w and w['name']))
    tipo_ok = An['type']['type'] == TIPO[T['tipo']]
    M = dict(exactas=sum(x['exacto'] for x in rl), casi=sum(x['casi'] for x in rl), cer=round(sum(min(1, x['cer']) for x in rl) / n, 4), fuente=sum(x['fuente'] for x in rl), pap=sum(x['papel_ok'] for x in pp), npap=len(pp),
             campos=sum(1 for c in campos if c[2]), ncampos=len(campos), rel=len(An['rel']), nrel=len(T.get('relaciones') or []))
    print(f"{f:24} tipo {'✓' if tipo_ok else '✗'}{An['type']['type']:12} exactas {M['exactas']}/{n} casi {M['casi']} CER {M['cer']} fuente {M['fuente']} papeles {M['pap']}/{M['npap']} campos {M['campos']}/{M['ncampos']} rel {M['rel']}/{M['nrel']}")
    for k in ['exactas', 'casi', 'fuente', 'pap', 'npap', 'campos', 'ncampos', 'rel', 'nrel']: add(k, M[k])
    add('n', n); add('tipo', int(tipo_ok)); add('docs', 1); add('cer', M['cer'])
    if V:
        for x in rl:
            if x['papel_ok'] is False: print('   papel', x['papel'], '←', x['got'], '|', x['texto'])
        for c in campos:
            if not c[2]: print('   campo', c[0], '=', c[1])
print(f"TOTAL {tot.get('docs',0)} docs: tipo {tot.get('tipo',0)} exactas {tot.get('exactas',0)}/{tot.get('n',0)} casi {tot.get('casi',0)} CER medio {tot.get('cer',0)/max(1,tot.get('docs',1)):.4f} fuente {tot.get('fuente',0)} papeles {tot.get('pap',0)}/{tot.get('npap',0)} campos {tot.get('campos',0)}/{tot.get('ncampos',0)} rel {tot.get('rel',0)}/{tot.get('nrel',0)}")
