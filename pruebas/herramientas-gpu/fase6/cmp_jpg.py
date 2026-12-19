import json,sys,collections
w={};r={}
for l in open(sys.argv[1]): j=json.loads(l); w[j['p']]=j
for l in open(sys.argv[2]): j=json.loads(l); r[j['p']]=j
c=collections.Counter(); malos=[]
for p,a in w.items():
    b=r.get(p)
    if b is None: c['falta_rs']+=1; malos.append((p,'falta')); continue
    if a.get('colgado'): c['web_colgado_rs_'+('err' if b.get('err') else 'ok')]+=1; continue
    if a.get('err') and b.get('err'): c['fallan_igual']+=1
    elif not a.get('err') and not b.get('err') and all(a[k]==b[k] for k in ('w','h','n','sha')): c['igual']+=1
    else: c['DISTINTO']+=1; malos.append((p,a.get('m') or a.get('sha'),b))
print(dict(c))
for m in malos[:15]: print(m)
