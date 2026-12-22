"""Normalización de papel y orientación por proyección horizontal robusta."""
from pathlib import Path
import numpy as np
import cv2
cv2.setNumThreads(1)

def inclinacion(a):
    mini=cv2.resize(a,(0,0),fx=.36,fy=.36,interpolation=cv2.INTER_AREA)
    h,w=mini.shape
    _,tinta=cv2.threshold(mini,0,255,cv2.THRESH_BINARY_INV | cv2.THRESH_OTSU)
    y,x=np.nonzero(tinta[h//12:-h//12,w//9:-w//9])
    if len(y)<500:return 0.
    y=y.astype('float32')+w//2
    x=x.astype('float32')-w*.4
    def valor(ang):
        lineas=np.bincount(np.rint(y-x*np.tan(np.radians(float(ang)))).astype('int32'))
        return float(np.sum(np.square(np.minimum(lineas,w*.4))))
    base=valor(0)
    ang=max(np.arange(-3,3.1,.25),key=valor)
    ang=max(np.arange(ang-.2,ang+.21,.05),key=valor)
    return float(ang) if abs(ang)>.10 and valor(ang)>base*1.012 else 0.

def corregir(img,dest,modo):
    a=cv2.imdecode(np.frombuffer(Path(img).read_bytes(),np.uint8),cv2.IMREAD_GRAYSCALE)
    if a is None:raise ValueError('Imagen ilegible')
    h,w=a.shape
    reducido=cv2.resize(a,(max(w//8,1),max(h//8,1)),interpolation=cv2.INTER_AREA)
    papel=cv2.morphologyEx(reducido,cv2.MORPH_CLOSE, np.ones((11,11),np.uint8))
    fondo=cv2.resize(cv2.GaussianBlur(papel,(9,9),0),(w,h))
    a=cv2.divide(a,np.maximum(fondo,90),scale=245)
    ang=inclinacion(a)
    if ang:
        m=cv2.getRotationMatrix2D((w/2,h/2),ang,1)
        a=cv2.warpAffine(a,m,(w,h),borderValue=255)
    if modo=='pequena':
        a=cv2.resize(a,(0,0),fx=.76,fy=.76,interpolation=cv2.INTER_AREA)
    elif modo=='fina':
        a=cv2.adaptiveThreshold(a,255,cv2.ADAPTIVE_THRESH_GAUSSIAN_C,cv2.THRESH_BINARY,55,26)
    elif modo!='papel':raise ValueError(modo)
    bien,b=cv2.imencode('.png',a,[cv2.IMWRITE_PNG_COMPRESSION,1])
    if not bien:raise ValueError('No se pudo codificar la página')
    Path(dest).write_bytes(b.tobytes())
