"""Intercalado 2× de un barrido de cuatro fases con referencia independiente."""
import cv2,numpy as np
from skimage.registration import phase_cross_correlation
from scipy.optimize import linear_sum_assignment

def fusionar(tomas):
    if len(tomas)!=4 or len(set(t.shape for t in tomas))!=1:
        raise ValueError('Se requieren cuatro imágenes de igual tamaño')
    h,w=tomas[0].shape
    f=[cv2.GaussianBlur(t,(3,3),.6).astype(float) for t in tomas]
    vectores=np.array([phase_cross_correlation(f[0],t,upsample_factor=30,normalization=None)[0] for t in f])
    fases=np.array([[0,0],[.5,.5],[.5,0],[0,.5]])
    error=np.linalg.norm(vectores[:,None,:]-fases,axis=2)
    filas,cols=linear_sum_assignment(error)
    if error[filas,cols].max()>.24:
        return None
    res=np.empty((2*h,2*w),np.uint8)
    y,x=np.mgrid[:h,:w].astype(np.float32)
    descartados=0
    for t,(dy,dx) in zip(tomas,fases[cols]):
        base=cv2.remap(tomas[0],x+float(dx),y+float(dy),cv2.INTER_CUBIC,borderMode=cv2.BORDER_REFLECT)
        movimiento=cv2.blur(cv2.absdiff(t,base),(9,9))>35
        descartados+=int(movimiento.sum())
        res[round(2*dy)::2,round(2*dx)::2]=np.where(movimiento,base,t)
    return res,vectores,descartados
