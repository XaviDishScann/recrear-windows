"""Retícula plana por correlación con máscara y consenso en coordenadas de celda."""
import numpy as np
import cv2
from scipy.signal import fftconvolve

def reticula(im, valida, limite=96, minimo=0.965):
    h,w=im.shape[:2]
    z=cv2.cvtColor(im,cv2.COLOR_RGB2GRAY).astype(float) if im.ndim==3 else im.astype(float)
    if not valida.any() or z[valida].std()<3:
        return None
    z=(z-z[valida].mean())*valida
    def corr(a,b):
        return fftconvolve(a,b[::-1,::-1],mode='full')[h-1:h+limite,w-1:w+limite]
    den=corr(z*z,valida)+corr(valida,z*z)
    sim=2*corr(z,z)/np.maximum(1,den)
    sim[corr(valida.astype(float),valida)<valida.sum()*.4]=0
    xs=np.where(sim[0,2:]>=minimo)[0]+2
    if not len(xs):
        return None
    a=int(xs[0])
    for c in range(1,len(sim)):
        b=int(np.argmax(sim[c,:a]))
        if sim[c,b]>=minimo:
            return a,b,c

def recuperar(im, valida, abc):
    a,b,c=abc
    y,x=np.indices(im.shape[:2])
    i=(y%c)*a+(x-y//c*b)%a
    n=np.bincount(i[valida],minlength=a*c)
    paleta=np.stack([np.bincount(i[valida],weights=canal[valida],minlength=a*c)
                      / np.maximum(n,1) for canal in im.transpose(2,0,1)],axis=-1)
    return np.rint(paleta[i]).astype('uint8'), n[i]>=2
