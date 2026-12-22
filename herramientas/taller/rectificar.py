"""Rectificación plana o curvada con marcas conocidas y control de pliegues."""
import cv2
import numpy as np
from scipy.interpolate import RBFInterpolator

def proy(m,p):
    return cv2.perspectiveTransform(p.astype(float).reshape(-1,1,2),m).reshape(-1,2)

def mapa(origen,destino,curva=False):
    h,_=cv2.findHomography(origen,destino,cv2.RANSAC,2) if not curva else cv2.findHomography(origen,destino)
    if h is None:raise ValueError('Referencias insuficientes')
    f=RBFInterpolator(origen,destino-proy(h,origen),smoothing=100) if curva else None
    def transformar(q):
        return proy(h,q)+(f(q) if curva else 0)
    return transformar

def aplicar(im,transformar,w,h):
    y,x=np.mgrid[:h,:w]
    m=transformar(np.c_[x.ravel(),y.ravel()]).reshape(h,w,2).astype('float32')
    u,v=np.gradient(m,axis=(1,0))
    if np.any(u[:,:,0]*v[:,:,1]-u[:,:,1]*v[:,:,0]<=0):
        raise ValueError('Pliegue en la transformación')
    return cv2.remap(im,m,None,cv2.INTER_LANCZOS4,borderValue=255)
