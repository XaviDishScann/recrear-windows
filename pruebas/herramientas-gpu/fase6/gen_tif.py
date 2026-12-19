import os, random, numpy as np, tifffile, io
from PIL import Image
D='/home/claude/w/fmt/tif'; R=random.Random(7); np.random.seed(7)
def img(w,h,c,dt=np.uint8):
    y,x=np.mgrid[0:h,0:w]
    a=np.zeros((h,w,c),np.float64)
    for k in range(c): a[...,k]=(x*(37+k*11)+y*(13+k*7)+((x//5+y//3)%2)*90)%256
    a+=np.random.randint(0,20,a.shape)
    if dt==np.uint16: a=a*257
    return np.clip(a,0,np.iinfo(dt).max).astype(dt)
k=0
def guarda(nombre,**kw):
    global k; k+=1
    try: tifffile.imwrite(os.path.join(D,f't{k:03d}_{nombre}.tif'),**kw)
    except Exception as e: print('no',nombre,e)
for (w,h) in [(1,1),(7,3),(33,17),(130,47)]:
    for comp in [None,'lzw','packbits','zlib']:
        for byteorder in ['<','>']:
            guarda(f'rgb_{w}x{h}_{comp}_{byteorder}',data=img(w,h,3),photometric='rgb',compression=comp,byteorder=byteorder)
            guarda(f'rgba_{w}x{h}_{comp}_{byteorder}',data=img(w,h,4),photometric='rgb',extrasamples=['unassalpha'],compression=comp,byteorder=byteorder)
            guarda(f'gray_{w}x{h}_{comp}_{byteorder}',data=img(w,h,1)[...,0],photometric='minisblack',compression=comp,byteorder=byteorder)
            guarda(f'grayw_{w}x{h}_{comp}_{byteorder}',data=img(w,h,1)[...,0],photometric='miniswhite',compression=comp,byteorder=byteorder)
            guarda(f'g16_{w}x{h}_{comp}_{byteorder}',data=img(w,h,1,np.uint16)[...,0],photometric='minisblack',compression=comp,byteorder=byteorder)
            guarda(f'rgb16_{w}x{h}_{comp}_{byteorder}',data=img(w,h,3,np.uint16),photometric='rgb',compression=comp,byteorder=byteorder)
            guarda(f'cmyk_{w}x{h}_{comp}_{byteorder}',data=img(w,h,4),photometric='separated',compression=comp,byteorder=byteorder)
            guarda(f'bilevel_{w}x{h}_{comp}_{byteorder}',data=(img(w,h,1)[...,0]>128),photometric='minisblack',compression=comp,byteorder=byteorder)
            pal=(np.random.randint(0,65536,(3,256))).astype(np.uint16)
            guarda(f'pal_{w}x{h}_{comp}_{byteorder}',data=img(w,h,1)[...,0],photometric='palette',colormap=pal,compression=comp,byteorder=byteorder)
            if comp in ('lzw','zlib'):
                guarda(f'pred_rgb_{w}x{h}_{comp}_{byteorder}',data=img(w,h,3),photometric='rgb',compression=comp,predictor=2,byteorder=byteorder)
                guarda(f'pred_g_{w}x{h}_{comp}_{byteorder}',data=img(w,h,1)[...,0],photometric='minisblack',compression=comp,predictor=2,byteorder=byteorder)
                guarda(f'pred_g16_{w}x{h}_{comp}_{byteorder}',data=img(w,h,1,np.uint16)[...,0],photometric='minisblack',compression=comp,predictor=2,byteorder=byteorder)
        if w>=33:
            guarda(f'tile_rgb_{w}x{h}_{comp}',data=img(w,h,3),photometric='rgb',compression=comp,tile=(16,16))
            guarda(f'tile_g_{w}x{h}_{comp}',data=img(w,h,1)[...,0],photometric='minisblack',compression=comp,tile=(32,16))
            guarda(f'strip_rps_{w}x{h}_{comp}',data=img(w,h,3),photometric='rgb',compression=comp,rowsperstrip=5)
            guarda(f'planar_{w}x{h}_{comp}',data=np.moveaxis(img(w,h,3),-1,0),photometric='rgb',planarconfig='separate',compression=comp)
# multipágina: la más grande gana
with tifffile.TiffWriter(os.path.join(D,'multi.tif')) as t:
    t.write(img(10,10,3),photometric='rgb'); t.write(img(40,30,3),photometric='rgb'); t.write(img(20,20,3),photometric='rgb')
# fax G3/G4 y JPEG con PIL
for (w,h) in [(33,17),(200,61),(1,1),(9,9)]:
    b=Image.fromarray(img(w,h,1)[...,0]>140).convert('1')
    for comp in ['group3','group4','tiff_ccitt']:
        k+=1
        try: b.save(os.path.join(D,f't{k:03d}_fax_{comp}_{w}x{h}.tif'),compression=comp)
        except Exception as e: print('no',comp,e)
    k+=1; Image.fromarray(img(w,h,3)).save(os.path.join(D,f't{k:03d}_jpeg_{w}x{h}.tif'),compression='jpeg')
    k+=1; Image.fromarray(img(w,h,3)).save(os.path.join(D,f't{k:03d}_adobedeflate_{w}x{h}.tif'),compression='tiff_adobe_deflate')
    k+=1; Image.fromarray(img(w,h,3)).save(os.path.join(D,f't{k:03d}_pildeflate_{w}x{h}.tif'),compression='tiff_deflate')
# rotos: cortados y con bytes cambiados
fs=sorted(os.listdir(D))
for f in fs:
    b=open(os.path.join(D,f),'rb').read()
    if R.random()<0.25: open(os.path.join(D,'cut_'+f),'wb').write(b[:R.randrange(8,len(b))])
    if R.random()<0.25:
        bb=bytearray(b)
        for _ in range(R.choice([1,3,8])): bb[R.randrange(8,len(bb))]=R.randrange(256)
        open(os.path.join(D,'mut_'+f),'wb').write(bytes(bb))
print(len(os.listdir(D)))
