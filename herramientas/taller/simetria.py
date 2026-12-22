"""Orden rotacional fundamental, sin suponer que todos los motivos coinciden."""
import numpy as np,cv2
def puntuar(a,centro=None,maximo=24):
    h,w=a.shape
    if centro is None:centro=((w-1)/2,(h-1)/2)
    cx,cy=centro
    rad=min(min(h,w)*.46,cx-1,cy-1,w-2-cx,h-2-cy)
    if rad<min(w,h)*.24:return {}
    polar=cv2.warpPolar(a,(144,1440),centro,rad,cv2.WARP_POLAR_LINEAR|cv2.INTER_LINEAR|cv2.WARP_FILL_OUTLIERS).astype('f')[:,12:]
    polar-=polar.mean(0)
    if polar.std()<4:return {}
    pot=np.sum(abs(np.fft.rfft(polar,axis=0))**2,axis=1)
    corr=np.fft.irfft(pot)
    corr/=corr[0]
    # Verificar todos los giros, no solo el primero.
    return {n:np.mean([corr[round(1440*k/n)] for k in range(1,n)]) for n in range(2,maximo+1)}

def estimar(a,centro=None,maximo=24):
    scores=puntuar(a,centro,maximo)
    if not scores:return None
    umbral=max(.73,max(scores.values())-.06)
    return max([n for n,c in scores.items() if c>=umbral],default=None)

def localizar(a,maximo=24):
    """Proponer centro por correlación de fase con versiones rotadas y validar todos los sectores."""
    from scipy.optimize import minimize
    h,w=a.shape
    if min(h,w)<48:return None
    escala=min(1,520/max(w,h))
    img=cv2.resize(a.astype('f'),None,fx=escala,fy=escala,interpolation=cv2.INTER_AREA)
    hh,ww=img.shape
    centro=np.array([(ww-1)/2,(hh-1)/2])
    img-=np.median(img)
    if img.std()<3:return None
    candidatos=[centro]
    for n in range(2,maximo+1):
        # Girar casi media vuelta para evitar inestabilidad numérica con ángulos pequeños.
        k=n//2 if n%2 else 1
        m=cv2.getRotationMatrix2D(tuple(centro),360*k/n,1)
        rot=cv2.warpAffine(img,m,(ww,hh))
        shift,res=cv2.phaseCorrelate(rot,img)
        if res<.04:continue
        c=centro+np.linalg.solve(np.eye(2)-m[:,:2],shift)
        if np.all(np.isfinite(c)) and np.linalg.norm(c-centro)<min(hh,ww)*.27:
            candidatos.append(c)
    mejor=None
    for q in candidatos:
        c=(q+.5)/escala-.5
        scores=puntuar(a,tuple(c),maximo)
        if not scores:continue
        n=max(scores,key=scores.get)
        if mejor is None or scores[n]>mejor[0]:mejor=(scores[n],c,n)
    if mejor is None or mejor[0]<.48:return None
    _,c,n=mejor
    def costo(z):
        return -puntuar(a,tuple(z),maximo).get(n,0)
    paso=.65/escala
    fit=minimize(costo,c,method='Nelder-Mead',options=dict(xatol=.025,maxiter=50,
                 initial_simplex=[c,c+[paso,0],c+[0,paso]]))
    c=fit.x
    n=estimar(a,tuple(c),maximo)
    return (*c,n) if n else None
