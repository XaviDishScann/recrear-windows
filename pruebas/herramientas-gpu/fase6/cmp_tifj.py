import json,collections
a=[json.loads(l) for l in open('/home/claude/w/fmt/web_tifj.jsonl')]; b=[json.loads(l) for l in open('/home/claude/w/fmt/rs_tifj.jsonl')]
A={x['p']:x['tiff'] for x in a}; B={x['p']:x.get('tiff') for x in b}
fallo=lambda v: isinstance(v,str)
cls=collections.Counter(); bad=[]
for p in A:
    wa,rb=A[p],B.get(p)
    if wa==rb: cls['igual_abre' if not fallo(wa) else 'igual_fallo']+=1
    elif fallo(wa) and fallo(rb) and wa!='colgado': cls['igual_fallo']+=1
    elif wa=='colgado' and fallo(rb): cls['web_se_cuelga_nativo_falla']+=1
    else: cls['DISTINTO']+=1; bad.append(p)
print(dict(cls))
c=collections.Counter((str(A[p])[:30], str(B.get(p))[:30]) for p in bad)
for k,v in c.most_common(30): print(v,k)
print(bad[:40])
