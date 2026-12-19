import json, codecs, os
D='/home/claude/w/lot/casos'; os.makedirs(D, exist_ok=True)
for f in os.listdir(D): os.remove(os.path.join(D,f))
k=[0]
def w(name, data):
    k[0]+=1
    open(f'{D}/{k[0]:04d}__{name}','wb').write(data if isinstance(data,bytes) else data.encode('utf-8'))
csvs = [
 "nombre,cargo\nAna,Jefa\nLuis,Dev\n", "nombre;cargo;tel\r\nAna;Jefa;1\r\nLuis;Dev;2", "a\tb\tc\n1\t2\t3\n", "a|b\n1|2\n3|4|5\n",
 'n,"x,y"\n"multi\nlínea","q""q"\n', 'a,b\n\n\n  \n1,2\n', '"abc', 'a,b,c\n1,2\n3\n', 'x\r1\r2\r', ',,\n,,\n',
 'nombre,nombre,,\n1,2,3,4\n', '1,2,10,b,a\nv1,v2,v10,vb,va\n', '\u00a0x\u00a0,\u3000y\n1,2\n', 'a;b,c\n1;2,3\n4;5,6\n',
 'solo una columna\nfila\n', '', '\n\n', 'a,b\n"1"2,3\n', 'a,b\n1,"2"x\n', '\ufeffnombre,edad\nAna,3\n',
 '{no es json, a, b}\n1,2,3\n', '[1,2\nfoo,bar\n', 'nombre,correo\nJosé Ñúñez,jose@ex.com\nRenée,  r@x  \n',
 'á,é\n"a ""b"" c",d\n', 'a,b\n1,2' + '\nx;y;z'*40, '"a\r\nb",c\r\nd,e\r\n', 'ünï,cödé\n1,2\n', 'id,valor\n001,0.50\n',
 'a, b ,c \n 1 , 2 ,3\n', '\t\n\ta\tb\n', 'a|b|c\n"x|y"|2|3\n', 'Columna A,,Columna A\n1,2,3\n', 'a,b\n😀,x\n',
]
for i,c in enumerate(csvs): w(f'c{i}.csv', c)
w('u16le.csv', codecs.BOM_UTF16_LE + 'nombre,ciudad\nÁngela,Málaga\n'.encode('utf-16-le'))
w('u16be.csv', codecs.BOM_UTF16_BE + 'nombre,ciudad\nÁngela,Málaga\n'.encode('utf-16-be'))
w('u16le_dosbom.csv', codecs.BOM_UTF16_LE*2 + 'a,b\n1,2\n'.encode('utf-16-le'))
w('u16le_impar.csv', codecs.BOM_UTF16_LE + 'a,b\n1,2\n'.encode('utf-16-le') + b'\x41')
w('u16le_suelto.csv', codecs.BOM_UTF16_LE + b'a\x00,\x00\x00\xd8\n\x00')
w('cp1252.csv', 'nombre,ciudad\nÁngela,Málaga €\n'.encode('cp1252'))
w('cp1252_raros.csv', b'a,b\n\x81\x8d\x8f\x90\x9d,\x80\x99\n')
w('utf8_dosbom.csv', b'\xef\xbb\xbf\xef\xbb\xbfa,b\n1,2\n')
w('utf8_malo.csv', b'a,b\n\xc3\x28,\xe9\n')
w('utf8_overlong.csv', b'a,b\n\xc0\xaf,x\n')
w('bytes0.csv', b'a,b\n\x00,\x01\n')
js = [
 [{"nombre":"Ana","cargo":"Jefa"},{"nombre":"Luis","tel":5}],
 {"datos":[{"a":1},{"a":2,"b":True}],"meta":{"n":2}},
 {"x":{"nombre":"A"},"y":{"nombre":"B","z":None}},
 {"solo":"uno","n":3},
 [1,"dos",True,None,3.5],
 [{"empresa":{"nombre":"ACME","dir":{"calle":"Sol"}},"tags":["a","b",1,None,{"k":1},[2,3]]}],
 [{"b":1,"2":2,"a":3,"1":4,"10":5,"01":6}],
 [{"__proto__":"x","a":1},{"constructor":"c"},{"toString":"t"},{"b":2}],
 [{"a":{"__proto__":{"q":1}}}],
 {},[], {"lista":[]}, {"l":[1,2]}, {"a":[{"x":1}],"b":[{"y":2}]},
 [{"n":1e21},{"n":1e-7},{"n":123456789012345678901234567890},{"n":-0.0},{"n":0.1}],
 [{"a":""},{"a":0},{"a":False}],
 [[1,2],[3,{"x":1}]],
 {"4294967294":{"a":1},"4294967295":{"a":2},"x":{"a":3}},
 [{"x":{}}, {"y":[[]]}], {"a":{"1":{"b":1}}}, [{"id":"x","1":"a"}], {"k":{"1":"a","id":"z"}},
]
for i,o in enumerate(js): w(f'j{i}.json', json.dumps(o, ensure_ascii=False))
w('jdup.json','[{"a":1,"b":2,"a":3}]'); w('jsurr.json','[{"a":"\\ud83d\\ude00","b":"\\ud800","c":"x\\u0000y"}]')
w('jsurrk.json','[{"k":[{"s":"\\udc00"}]}]'); w('jbom.json','\ufeff[{"a":1}]'); w('jws.json',' \r\n\t[{"a":1}] \n')
w('jesc.json','[{"a":"\\"\\\\\\/\\b\\f\\n\\r\\t"}]'); w('jctl.json','[{"a":{"b":["\\u001f","\\u007f"]}}]')
w('j_noext.txt','[{"a":1}]'); w('j_noext2.dat','  {"x":{"a":1}}'); w('jbad_noext.txt','{"a":1,}\nfoo,bar\n')
w('jprim.json','"hola"'); w('jnum.json','42'); w('jnull.json','null'); w('jtrue.json','true')
w('jproto_top.json','{"__proto__":{"a":1},"b":{"a":2}}'); w('jnums.json','[{"a":[1e300,5e-324,-1.5,100,1e21,123e-20]}]')
w('jdeep.json','['*20000+']'*20000); w('jdeepo.json','{"a":'*20000+'1'+'}'*20000)
bad = ['{', '[', '[1', '[1,', '[1,]', '{"a"', '{"a":', '{"a":1', '{"a":1,', '{"a":1,}', "{'a':1}", '{a:1}', '[01]', '[-]', '[1.]', '[1e]', '[1e+]',
 '["abc', '["a\\x"]', '["\\u12G4"]', '["\\u12"]', '["a\nb"]', '[tru]', '[trux]', '[nul', 'nulx', '[1] 2', '[1]x', 'x', 'NaN', 'Infinity', 'undefined',
 '[object Object]', '', ' ', '[1 2]', '{"a" 1}', '{"a":1 "b":2}', '{"a":1}}', '[1]]', ',', ':', ']', '}', '[,1]', '["a"]x' + 'y'*30,
 'x'*40, '[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,]', '{"aaaaaaaaaaaaaa":1,"bbbbbbbbbbbbbbbbbbb" 2}', '[\n1,\n2\n,]', '[\r\n1,\r2\r\n x]', '[1,\u00e9]',
 '[1,\u4e2d]', '😀', '[1,"\\', '[-0x1]', '[+1]', '[.5]', '[1.5e3x]', '"\t"', '[\u00a0]', '{"a":1,"a":}', '[1]\u00a0', '[1]😀', 'x😀'*12, '[1,tru', '[t', '[f]', '[fals', 'n', '"\\u', '"\\', '-', '1.', '1e', '01', '-01']
for i,b_ in enumerate(bad): w(f'jbad{i}.json', b_)
print(k[0])
