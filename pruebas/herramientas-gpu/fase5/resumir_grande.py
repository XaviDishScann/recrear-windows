import json,collections
D='/home/claude/w/grande'
rows=[l.rstrip('\n').split('\t') for l in open(D+'/resumen.tsv') if l.strip() and l.strip()!='FIN']
c=collections.Counter(); malos=[]
for k,s,n,eb,eg,p in rows:
    try: jb=json.loads(open(f'{D}/{k}.base.json').read().strip().splitlines()[-1])
    except Exception: jb={'error':'sin salida (exit %s)'%eb}
    try: jg=json.loads(open(f'{D}/{k}.gpu.json').read().strip().splitlines()[-1])
    except Exception: jg={'error':'sin salida (exit %s)'%eg}
    if 'error' in jb or 'error' in jg:
        r='ambos_fallan_igual' if jb.get('error')==jg.get('error') else 'DISTINTO_error'
    else:
        ok = jg['todo_igual'] and jb['sha']==jg['sha_cpu']==jg['sha_gpu'] and jg['quedan']==[0,0,0,0] and jb['quedan']==0 and jb['quedan_svg']==0
        r='igual' if ok else 'DISTINTO'
    c[(s,r)]+=1
    if r.startswith('DISTINTO'): malos.append((k,p,jb.get('error'),jg.get('error')))
print(dict(c)); print(malos[:10])
