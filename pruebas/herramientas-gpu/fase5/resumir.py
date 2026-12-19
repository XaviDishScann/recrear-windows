import json,os,sys,collections
D='/home/claude/w/corpus'
rows=[l.rstrip('\n').split('\t') for l in open(D+'/resumen.tsv') if l.strip() and l.strip()!='FIN']
tiempo=lambda k: k.startswith('ms_') or k in ('gpu','hilos')
res=collections.Counter(); por=collections.Counter(); malos=[]; tb=tg=0
for k,s,n,eb,eg,igual,p in rows:
    eb_t=open(f'{D}/{k}.base.err').read().strip(); eg_t=open(f'{D}/{k}.gpu.err').read().strip()
    if eb!='0' or eg!='0':
        c='ambos_fallan_igual' if (eb==eg and eb_t==eg_t) else 'DISTINTO_error'
    else:
        jb=json.loads(open(f'{D}/{k}.base.json').read().strip().splitlines()[-1]); jg=json.loads(open(f'{D}/{k}.gpu.json').read().strip().splitlines()[-1])
        campos_ok=all(jb[x]==jg.get(x) for x in jb if not tiempo(x))
        c='igual' if (igual=='igual' and campos_ok) else 'DISTINTO'
        if c=='igual': tb+=jb['ms_pm']; tg+=jg['ms_pm']
        if c=='igual' and not (jg.get('quedan')==0 and jg.get('quedan_svg')==0): c='igual_pero_quedan'
    res[c]+=1; por[(s,c)]+=1
    if c.startswith('DISTINTO') or c=='igual_pero_quedan': malos.append((k,s,c,p))
print(dict(res)); print(dict(por)); print('ms_pm base',tb,'gpu',tg); print(malos[:10])
