import json,sys
m={x['image_id']:x for x in json.load(open('/tmp/work/bench/fa/muestra.json'))}
def load(f):
  R={}
  for l in open(f): v=json.loads(l); R[v['id']]=v
  return R
A=load(sys.argv[1]); B=load(sys.argv[2])
ok=lambda v,t: bool(v['af']) and v['af'][0]['fam']==t['font_family'] and v['af'][0]['wt']==int(t['font_weight']) and v['af'][0]['it']==(t['italic']=='true')
ids=[i for i in B if i in A]; a=sum(ok(A[i],m[i]) for i in ids); b=sum(ok(B[i],m[i]) for i in ids)
print(f"{len(ids)} comunes: antes {a}, ahora {b}")
for i in ids:
  x=ok(A[i],m[i]); y=ok(B[i],m[i])
  if x!=y: print(' MEJORA' if y else ' EMPEORA', i, m[i]['font_family'], m[i]['font_weight'], '| antes', A[i]['af'][0]['fam'] if A[i]['af'] else None, '| ahora', B[i]['af'][0]['fam'] if B[i]['af'] else None)
