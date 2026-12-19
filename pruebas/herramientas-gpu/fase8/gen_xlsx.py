import os, zipfile, io, datetime, random, xlsxwriter, openpyxl
from openpyxl.styles import NamedStyle
D='/home/claude/w/lot/xlsx'; os.makedirs(D, exist_ok=True)
for f in os.listdir(D): os.remove(os.path.join(D,f))
k=[0]
def nm(n): k[0]+=1; return f'{D}/{k[0]:04d}__{n}'
# xlsxwriter: tipos de celda
wb=xlsxwriter.Workbook(nm('tipos.xlsx')); ws=wb.add_worksheet('Datos')
d=wb.add_format({'num_format':'dd/mm/yyyy'}); dt=wb.add_format({'num_format':'yyyy-mm-dd hh:mm'}); cu=wb.add_format({'num_format':'[$-409]mmmm d, yyyy'}); q=wb.add_format({'num_format':'"day" 0.00'}); pct=wb.add_format({'num_format':'0.00%'})
ws.write_row(0,0,['nombre','num','fecha','hora','texto','bool','pct','custom','q'])
vals=[('Ana',1),('Luis',0.1+0.2),('María',123456789012345678),('X',-0.0),('Y',1e21),('Z',1e-7),('W',2.5),('V',1/3),('U',-12.5e10)]
for i,(n,v) in enumerate(vals):
    r=i+1; ws.write(r,0,n); ws.write_number(r,1,v); ws.write_datetime(r,2,datetime.datetime(2020,1,1)+datetime.timedelta(days=i*37),d)
    ws.write_datetime(r,3,datetime.datetime(1999,12,31,23,59)+datetime.timedelta(hours=i*5),dt); ws.write_string(r,4,'  hola  ' if i%2 else 'Ñandú'); ws.write_boolean(r,5,i%2==0); ws.write_number(r,6,i/7,pct); ws.write_number(r,7,40000+i,cu); ws.write_number(r,8,i,q)
ws.write_formula(10,0,'=1+1',None,2); ws.write_formula(10,1,'="ab"&"c"',None,'abc'); ws.write_formula(10,2,'=1/0',None,'#DIV/0!')
ws.write_rich_string(11,0,'Uno ',wb.add_format({'bold':True}),'dos',' tres')
ws.write(20,5,'lejos'); ws.write(25,0,'fin')
ws2=wb.add_worksheet('Notas'); ws2.write(0,0,'nota')
ws3=wb.add_worksheet('Vacía')
wb.close()
# 1904
wb=xlsxwriter.Workbook(nm('d1904.xlsx'),{'date_1904':True}); ws=wb.add_worksheet(); f=wb.add_format({'num_format':'d/m/yy'}); ws.write_row(0,0,['f','n']); ws.write_datetime(1,0,datetime.datetime(2001,2,3),f); ws.write(1,1,3); wb.close()
# openpyxl: varias hojas, sparse, estilos de fecha integrados
wb=openpyxl.Workbook(); ws=wb.active; ws.title='Hoja con espacios'
ws['A1']='id'; ws['B1']='valor'; ws['D1']='lejos'
for i in range(2,30): ws[f'A{i}']=i; ws[f'B{i}']=i*1.5
ws['C5']=datetime.date(2023,5,6); ws['C6']=datetime.datetime(2023,5,6,7,8,9); ws['C7']=datetime.time(13,30)
ws['E10']=True; ws['F11']='=SUM(A2:A5)'
ws2=wb.create_sheet('Segunda'); ws2.append(['a','b']); ws2.append([1,None,3]); ws2.append([]); ws2.append(['x'])
wb.save(nm('openpyxl.xlsx'))
wb=openpyxl.Workbook(); ws=wb.active
for r in range(1,200):
    ws.append([f'n{r}', r, r*0.25, f'=A{r}', None, 'ü'*(r%4)])
wb.save(nm('grande.xlsx'))
# a mano: XML propio dentro del zip
def zipx(name, files, method=zipfile.ZIP_DEFLATED):
    p=nm(name); z=zipfile.ZipFile(p,'w',method)
    for fn,data in files.items(): z.writestr(fn,data)
    z.close(); return p
WB='<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="S1" sheetId="1" r:id="rId1"/></sheets></workbook>'
RELS='<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="x" Target="worksheets/sheet1.xml"/></Relationships>'
def hoja(rows): return '<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>'+rows+'</sheetData></worksheet>'
SST='<sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><si><t>uno</t></si><si><r><t>do</t></r><r><t xml:space="preserve">s </t></r><rPh sb="0" eb="1"><t>ふりがな</t></rPh></si><si><t>a&amp;b &lt;c&gt; &#233;&#x1F600;</t></si><si><t>línea\r\nnueva\rotra</t></si></sst>'
zipx('a_mano.xlsx',{'xl/workbook.xml':WB,'xl/_rels/workbook.xml.rels':RELS,'xl/sharedStrings.xml':SST,'xl/worksheets/sheet1.xml':hoja(
 '<row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c><c r="C1" t="s"><v>2</v></c><c r="D1" t="s"><v>3</v></c></row>'
 '<row r="3"><c r="B3" t="inlineStr"><is><t>en línea</t></is></c><c t="b"><v>1</v></c><c t="b"><v>0</v></c><c t="e"><v>#N/A</v></c><c t="str"><v>fórmula</v></c></row>'
 '<row r="2"><c r="A2"><v> 12 </v></c><c r="B2" t="s"><v>01</v></c><c r="C2" t="s"><v>9</v></c><c r="D2" t="s"><v>abc</v></c><c r="E2"><v>0x1F</v></c><c r="F2"><v>1e400</v></c><c r="G2"><v>abc</v></c></row>'
 '<row><c><v>7</v></c></row><row r="0"><c><v>8</v></c></row><row r="-3"><c><v>9</v></c></row><row r="1.5"><c><v>10</v></c></row>'
 '<row r="10"><c r="a10"><v>min</v></c><c r="10"><v>sin letras</v></c><c r="AA10"><v>lejos</v></c></row>'
 '<row r="1"><c r="E1"><v>añadida</v></c></row>')})
zipx('stored.xlsx',{'xl/workbook.xml':WB,'xl/_rels/workbook.xml.rels':RELS,'xl/worksheets/sheet1.xml':hoja('<row r="1"><c><v>1</v></c></row>')},zipfile.ZIP_STORED)
zipx('sin_wb.xlsx',{'xl/otro.xml':'<a/>'})
zipx('sin_rels.xlsx',{'xl/workbook.xml':WB,'xl/worksheets/sheet1.xml':hoja('<row r="1"><c><v>1</v></c></row>')})
zipx('sin_hojas.xlsx',{'xl/workbook.xml':'<workbook><sheets/></workbook>'})
zipx('rid_raro.xlsx',{'xl/workbook.xml':'<workbook xmlns:x="u"><sheets><sheet name="" x:id="rId1"/><sheet name="B" id="rId2"/><sheet name="C"/></sheets></workbook>',
  'xl/_rels/workbook.xml.rels':'<Relationships><Relationship Id="rId1" Target="/xl/worksheets/s1.xml"/><Relationship Id="rId2" Target="./worksheets/s2.xml"/><Relationship Target="x"/></Relationships>',
  'xl/worksheets/s1.xml':hoja('<row><c><v>1</v></c></row>'),'xl/worksheets/s2.xml':hoja('<row><c><v>2</v></c><c><v>3</v></c></row><row><c><v>4</v></c></row>')})
STY='<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><numFmts><numFmt numFmtId="164" formatCode="[Red]0.00"/><numFmt numFmtId="165" formatCode="&quot;mes&quot; 0"/><numFmt numFmtId="166" formatCode="yy"/><numFmt numFmtId="abc" formatCode="d"/></numFmts><cellXfs><xf numFmtId="0"/><xf numFmtId="14"/><xf numFmtId="164"/><xf numFmtId="165"/><xf numFmtId="166"/><xf numFmtId="47"/><xf numFmtId="abc"/><xf/><xf numFmtId="22"/></cellXfs></styleSheet>'
zipx('estilos.xlsx',{'xl/workbook.xml':WB.replace('<sheets>','<workbookPr date1904="true"/><sheets>'),'xl/_rels/workbook.xml.rels':RELS,'xl/styles.xml':STY,'xl/worksheets/sheet1.xml':hoja(''.join(f'<row r="{i+1}"><c s="{i}"><v>{v}</v></c></row>' for i,v in enumerate(['45000.5','45000.5','45000.5','45000.5','45000.5','0.75','45000.5','45000.5','-1','2958465.999999','99999999999'])))})
zipx('fechas.xlsx',{'xl/workbook.xml':WB,'xl/_rels/workbook.xml.rels':RELS,'xl/styles.xml':'<styleSheet><cellXfs><xf numFmtId="14"/></cellXfs></styleSheet>','xl/worksheets/sheet1.xml':hoja(''.join(f'<row><c s="0"><v>{v}</v></c></row>' for v in ['0','1','60','61','-693593','2958465','1e15','1e20','25569.000005787','0.5','abc','NaN']))})
zipx('xml_ns.xlsx',{'xl/workbook.xml':WB,'xl/_rels/workbook.xml.rels':RELS,'xl/worksheets/sheet1.xml':'<x:worksheet xmlns:x="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><x:sheetData><x:row r="1"><x:c r="A1" t="inlineStr"><x:is><x:t>ns</x:t></x:is></x:c></x:row></x:sheetData></x:worksheet>'})
zipx('cdata.xlsx',{'xl/workbook.xml':WB,'xl/_rels/workbook.xml.rels':RELS,'xl/worksheets/sheet1.xml':hoja('<row><c t="inlineStr"><is><t><![CDATA[<a & b>]]></t><t> y más</t></is></c><!-- comentario --><?pi algo?></row>')})
zipx('bom.xlsx',{'xl/workbook.xml':'\ufeff'+WB,'xl/_rels/workbook.xml.rels':RELS,'xl/worksheets/sheet1.xml':hoja('<row><c><v>1</v></c></row>')})
zipx('nombres.xlsx',{'/xl/workbook.xml':WB,'xl/_rels/workbook.xml.rels':RELS,'xl/worksheets/sheet1.xml':hoja('<row><c><v>1</v></c></row>')})
zipx('cabecera.xlsx',{'xl/workbook.xml':WB,'xl/_rels/workbook.xml.rels':RELS,'xl/worksheets/sheet1.xml':hoja('<row><c t="inlineStr"><is><t> nombre </t></is></c><c t="inlineStr"><is><t>nombre</t></is></c><c/><c t="inlineStr"><is><t>2</t></is></c><c t="inlineStr"><is><t>1</t></is></c></row><row><c><v>1</v></c><c><v>2</v></c><c><v>3</v></c><c><v>4</v></c><c><v>5</v></c></row>')})
# zips rotos
good=open(f'{D}/0001__tipos.xlsx','rb').read()
for n in (10, 30, 200, len(good)//2, len(good)-10, len(good)-23): open(nm(f'corta{n}.xlsx'),'wb').write(good[:n])
open(nm('pk_solo.xlsx'),'wb').write(b'PK')
bad=bytearray(good); i=good.rfind(b'PK\x05\x06'); bad[i+16:i+20]=(len(good)+100).to_bytes(4,'little'); open(nm('cd_fuera.xlsx'),'wb').write(bad)
bad=bytearray(good); bad[i+10:i+12]=(500).to_bytes(2,'little'); open(nm('cd_cuenta.xlsx'),'wb').write(bad)
bad=bytearray(good); j=good.find(b'PK\x01\x02'); bad[j+10:j+12]=(99).to_bytes(2,'little'); open(nm('metodo99.xlsx'),'wb').write(bad)
# método 99 en workbook.xml
z=zipfile.ZipFile(io.BytesIO(good)); names=z.namelist(); 
bad=bytearray(good); pos=0
while True:
    j=bad.find(b'PK\x01\x02',pos)
    if j<0: break
    nl=int.from_bytes(bad[j+28:j+30],'little'); name=bytes(bad[j+46:j+46+nl])
    if name==b'xl/workbook.xml': bad[j+10:j+12]=(99).to_bytes(2,'little')
    pos=j+4
open(nm('metodo99_wb.xlsx'),'wb').write(bad)
# deflate roto dentro de una hoja
bad=bytearray(good); j=good.find(b'PK\x03\x04'); 
for jj in range(3):
    j=good.find(b'PK\x03\x04',j+4)
lo=j; nl=int.from_bytes(good[lo+26:lo+28],'little'); xl=int.from_bytes(good[lo+28:lo+30],'little'); d0=lo+30+nl+xl
for t in range(d0, d0+8): bad[t]^=0xFF
open(nm('deflate_roto.xlsx'),'wb').write(bad)
open(nm('viejo.xls'),'wb').write(b'\xd0\xcf\x11\xe0 hola')
open(nm('pk_csv.csv'),'wb').write(b'PK,no\n1,2\n')
print(k[0])
