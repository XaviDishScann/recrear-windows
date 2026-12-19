import os,sys
from PIL import Image
C='/mnt/project-files/recrear-prueba/corpus'
out=[]
for s in ['train','holdout']:
  for f in sorted(os.listdir(os.path.join(C,s))):
    if f.lower().endswith(('.png','.jpg','.jpeg')):
      p=os.path.join(C,s,f)
      try: im=Image.open(p); n=im.size[0]*im.size[1]
      except Exception: n=0
      out.append((n,s,p))
out.sort()
for n,s,p in out: print(f"{n}\t{s}\t{p}")
