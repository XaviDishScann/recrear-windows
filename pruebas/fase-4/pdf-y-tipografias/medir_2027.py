from PIL import Image; import numpy as np, sys
from scipy import ndimage
box=(190,600,960,690); C=sys.argv[1]; T=sys.argv[2]
A=lambda p: np.asarray(Image.open(p).convert('RGB')).astype(int)
ch=A(C); t=A(T); m=np.zeros(ch.shape[:2],bool); m[box[1]:box[3],box[0]:box[2]]=True
d=np.abs(ch-t).max(2)
print('zona: px>8',(d[m]>8).sum(),'>32',(d[m]>32).sum(),'>64',(d[m]>64).sum(),'max',d[m].max())
a=255-np.asarray(Image.open(C).convert('L').crop(box)).astype(float); b=255-np.asarray(Image.open(T).convert('L').crop(box)).astype(float)
la,na=ndimage.label(a>40); lb,nb=ndimage.label(b>40)
ca=sorted(zip(ndimage.center_of_mass(a,la,range(1,na+1)),ndimage.sum(a,la,range(1,na+1))),key=lambda t:t[0][1]); cb=sorted(zip(ndimage.center_of_mass(b,lb,range(1,nb+1)),ndimage.sum(b,lb,range(1,nb+1))),key=lambda t:t[0][1])
e=[]
for (p,m) in ca:
  (q,n)=min(cb,key=lambda t:(t[0][0]-p[0])**2+(t[0][1]-p[1])**2); e.append((p[1]-q[1],p[0]-q[0],m/n))
print('letras',na,nb,'max dx %.3f max dy %.3f tinta %.4f..%.4f'%(max(abs(x[0]) for x in e),max(abs(x[1]) for x in e),min(x[2] for x in e),max(x[2] for x in e)))
