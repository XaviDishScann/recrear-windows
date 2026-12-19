import json,sys,collections
D=sys.argv[1]
w={}; r={}
for l in open(D+'.web.jsonl'): j=json.loads(l); w[j['p']]=j['r']
for l in open(D+'.rs.jsonl'): j=json.loads(l); r[j['p']]=j['r']
c=collections.Counter(); malos=[]
for p in r:
    a=w.get(p); b=r[p]
    if a is None: c['falta_web']+=1; malos.append((p,'falta web',b)); continue
    if a==b: c['igual_'+('err' if 'err' in a else a.get('kind'))]+=1
    else: c['DISTINTO']+=1; malos.append((p,a,b))
print(dict(c))
for m in malos[:int(sys.argv[2]) if len(sys.argv)>2 else 12]:
    print('---',m[0]); print(' web:',json.dumps(m[1],ensure_ascii=True)[:400]); print(' rs :',json.dumps(m[2],ensure_ascii=True)[:400])
