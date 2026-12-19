import struct, gzip, os, random, zlib
D='/home/claude/w/fmt/casos'; R=random.Random(2026)
def w(n,b): open(os.path.join(D,n),'wb').write(b)
def packbits(row):
    out=bytearray(); i=0; n=len(row)
    while i<n:
        j=i
        while j+1<n and row[j+1]==row[i] and j-i<127: j+=1
        if j>i: out+=bytes([(257-(j-i+1))&0xff,row[i]]); i=j+1; continue
        j=i
        while j+1<n and row[j+1]!=row[j] and j-i<127: j+=1
        if j+1>=n: j=n-1
        out+=bytes([j-i])+bytes(row[i:j+1]); i=j+1
    return bytes(out)
def psd(nombre, w_, h, mode, dep, ch, comp, ver=1, transp=False, pal=None, ruido=0):
    bpr=(w_+7)>>3 if dep==1 else w_*dep//8
    planes=[]
    for c in range(ch):
        if R.random()<0.3: planes.append(bytes([R.randrange(256)])*(bpr*h))
        else: planes.append(bytes(R.randrange(256) if R.random()<0.7 else (x*7+c*31)&255 for x in range(bpr*h)))
    cm=b''
    if mode==2: cm=bytes(R.randrange(256) for _ in range(768))
    hdr=b'8BPS'+struct.pack('>H6sHIIHH',ver,b'\0'*6,ch,h,w_,dep,mode)+struct.pack('>I',len(cm))+cm+struct.pack('>I',0)
    if transp:
        lay=struct.pack('>I',2)+struct.pack('>h',-1)
        hdr+= (struct.pack('>I',len(lay))+lay) if ver==1 else (struct.pack('>II',0,len(lay)+4)+struct.pack('>II',0,2)+struct.pack('>h',-1)+b'\0\0')
    else:
        hdr+= struct.pack('>I',0) if ver==1 else struct.pack('>II',0,0)
    hdr+=struct.pack('>H',comp)
    if comp==0: body=b''.join(planes)
    else:
        filas=[[packbits(p[y*bpr:(y+1)*bpr]) for y in range(h)] for p in planes]
        body=b''.join((struct.pack('>H',len(r)) if ver==1 else struct.pack('>I',len(r))) for c in filas for r in c)+b''.join(r for c in filas for r in c)
    data=bytearray(hdr+body)
    for _ in range(ruido): data[R.randrange(len(data))]=R.randrange(256)
    w(nombre,bytes(data))
k=0
for mode,deps,ch in [(0,[1,8],1),(1,[8,16],1),(1,[8],2),(2,[8],1),(3,[8,16],3),(3,[8,16],4),(3,[8],5),(4,[8,16],4),(4,[8],5)]:
    for dep in deps:
        for comp in [0,1]:
            for ver in [1,2]:
                for transp in [False,True]:
                    k+=1; psd(f'p{k:03d}_m{mode}_d{dep}_c{ch}_z{comp}_v{ver}_t{int(transp)}.psd', R.choice([1,3,8,33,57]), R.choice([1,2,9,20]), mode, dep, ch, comp, ver, transp)
# rotos: cortados y con bytes cambiados
for i in range(60):
    k+=1; mode=R.choice([0,1,2,3,4]); dep=R.choice([1,8,16]); ch=R.choice([1,3,4,5])
    psd(f'r{k:03d}.psd', R.choice([1,5,17]), R.choice([1,4,7]), mode, dep, ch, R.choice([0,1,2]), R.choice([1,2,3]), R.random()<0.5, ruido=R.choice([0,1,3,10]))
for f in sorted(os.listdir(D)):
    if f.startswith('p') and R.random()<0.4:
        b=open(os.path.join(D,f),'rb').read(); w('cut_'+f, b[:R.randrange(4,len(b))])
# sniff
svg='<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="5" height="5"/></svg>'
casos={'s_plain.svgx':svg,'s_xml.x':'<?xml version="1.0"?>\n'+svg,'s_xmlcom.x':'<?xml version="1.0"?><!-- hola -->\n<!--b-->'+svg,
 's_doctype.x':'<?xml version="1.0"?>\n<!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "x">\n'+svg,'s_up.x':'<?XML version="1.0"?><SVG>','s_sp.x':'  \n\t<?xml?><svg>',
 's_bom.x':'\ufeff<?xml?><svg\n>','s_bom2.x':'\ufeff\ufeff<?xml?><svg>','s_nbsp.x':'\u00a0\u3000<?xml?><svg>','s_doc_only.x':'<!DOCTYPE svg><svg>','s_xml_no_svg.x':'<?xml version="1.0"?><html>',
 's_xml_late_svg.x':'<?xml version="1.0"?>'+' '*1100+'<svg>','s_svgfoo.x':'<?xml?><svgfoo>','s_long_s.x':'<?xml?><\u017fvg>','s_html.x':'<html><svg></svg></html>',
 's_tabsvg.x':'<?xml?><svg\t','s_ffeff_mid.x':'<?xml?>\ufeff<svg>'}
for n,t in casos.items(): w(n,t.encode('utf-8'))
bins={'b_pdf_late.x':b'x'*1000+b'%PDF-1.4','b_pdf_toolate.x':b'x'*1020+b'%PDF-1.4','b_tiff_ii.x':b'II*\x00rest','b_tiff_mm.x':b'MM\x00*rest','b_bigtiff.x':b'II+\x00rest',
 'b_heic.x':b'\0\0\0\x18ftypheic....','b_mif1.x':b'\0\0\0\x18ftypmif1','b_avif.x':b'\0\0\0\x18ftypavif','b_ftypmp4.x':b'\0\0\0\x18ftypisom','b_jxl.x':b'\xff\x0a\0\0','b_jxl2.x':b'\0\0\0\x0cJXL \r\n\x87\n',
 'b_ole.x':b'\xd0\xcf\x11\xe0abcd','b_ps.x':b'%!PS-Adobe','b_eps.x':b'\xc5\xd0\xd3\xc6....','b_djvu.x':b'AT&TFORM....','b_short.x':b'abc','b_4.x':b'abcd','b_empty.x':b'',
 'b_zip_docx.x':b'PK\x03\x04'+b'\0'*26+b'word/document.xml','b_zip_xlsx.x':b'PK\x03\x04'+b'\0'*26+b'xl/workbook.xml','b_zip_pptx.x':b'PK\x03\x04....ppt/slides','b_zip_odf.x':b'PK\x03\x04....mimetypeapplication/vnd.oasis.opendocument.text',
 'b_zip_ct.x':b'PK\x03\x04....[Content_Types].xml','b_zip.x':b'PK\x03\x04....foto.png','b_zip_late.x':b'PK\x03\x04'+b'\0'*4000+b'word/','b_zip_toolate.x':b'PK\x03\x04'+b'\0'*4100+b'word/',
 'b_png.x':b'\x89PNG\r\n\x1a\n','b_utf8bad.x':b'\xff\xfe<\0?\0x\0','b_bad_then_svg.x':b'\xc3<?xml?><svg>'}
for n,b in bins.items(): w(n,b)
w('g_svgz.x', gzip.compress(svg.encode())); w('g_xml_svgz.x', gzip.compress(('<?xml version="1.0"?>\n'+svg).encode())); w('g_txt.x', gzip.compress(b'hola'))
w('g_trunc.x', gzip.compress(svg.encode())[:-6]); w('g_junk.x', gzip.compress(svg.encode())+b'junk'); w('g_multi.x', gzip.compress(svg.encode())+gzip.compress(b'x'))
w('g_bom.x', gzip.compress(('\ufeff'+svg).encode())); w('g_late.x', gzip.compress((' '*5000+svg).encode())); w('g_badcrc.x', (lambda z: z[:-8]+b'\0\0\0\0'+z[-4:])(gzip.compress(svg.encode())))
print(len(os.listdir(D)))
