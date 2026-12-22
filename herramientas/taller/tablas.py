"""Localiza la cuadrícula de una tabla en la imagen."""
import cv2, numpy as np

def grupos(hist,umbral):
    p=np.flatnonzero(hist>=umbral)
    return [int(np.median(g)) for g in np.split(p,np.where(np.diff(p)>1)[0]+1) if g.size]

def celdas(gray):
    h,w=gray.shape
    mask=cv2.adaptiveThreshold(gray,255,cv2.ADAPTIVE_THRESH_MEAN_C,cv2.THRESH_BINARY_INV,21,34)
    def reglas(a):
        l=max(10,a.shape[1]//6)
        m=cv2.morphologyEx(a,cv2.MORPH_CLOSE,np.ones((1,4),np.uint8))
        m=cv2.morphologyEx(m,cv2.MORPH_OPEN,np.ones((1,l),np.uint8))
        return grupos((m>0).sum(axis=1),a.shape[1]*.38)
    yy,xx=reglas(mask),reglas(mask.T)
    return [(x+2,y+2,r,b) for y,b in zip(yy,yy[1:]) for x,r in zip(xx,xx[1:])]


def _rejilla_completa(gray,cajas):
    """Reservar el método geométrico para bordes continuos en ambas direcciones."""
    if not cajas:return False
    xs=sorted({x-2 for x,y,r,b in cajas}|{r for x,y,r,b in cajas})
    ys=sorted({y-2 for x,y,r,b in cajas}|{b for x,y,r,b in cajas})
    if len(xs)<3 or len(ys)<3:return False
    if min(np.diff(xs))<7 or min(np.diff(ys))<7:return False
    tinta=cv2.adaptiveThreshold(gray,255,cv2.ADAPTIVE_THRESH_MEAN_C,cv2.THRESH_BINARY_INV,21,34)
    # Un bloque interior puede tener líneas completas y dejar columnas sin
    # detectar en los extremos. Ignoramos títulos y notas fuera de las filas.
    cuerpo=tinta[ys[0]:ys[-1]]
    for lado in (cuerpo[:,:max(0,xs[0]-3)],cuerpo[:,xs[-1]+4:]):
        if lado.size and np.mean(np.count_nonzero(lado,axis=1)>=2)>.08:
            return False
    for mascara,aa,bb in [(tinta,ys,xs),(tinta.T,xs,ys)]:
        for pos in aa:
            linea=mascara[max(0,pos-1):pos+2,bb[0]:bb[-1]].any(axis=0)
            if linea.mean()<.96:return False
            # Detectar huecos locales aunque una línea sea larga.
            if any(linea[i-bb[0]:j-bb[0]].mean()<.86 for i,j in zip(bb,bb[1:])):
                return False
    return True


def analizar_tabla(imagen,metodo='auto'):
    """Devuelve celdas lógicas con fila, columna y extensión para la exportación."""
    gris=np.asarray(imagen.convert('L'))
    if metodo not in ('auto','base','small','rejilla'):
        raise ValueError('Método de tabla desconocido.')
    if metodo in ('auto','rejilla'):
        cajas=celdas(gris)
        if metodo=='rejilla' or _rejilla_completa(gris,cajas):
            xs=sorted({x for x,y,r,b in cajas})
            ys=sorted({y for x,y,r,b in cajas})
            c=[dict(fila=i//len(xs),columna=i%len(xs),filas=1,columnas=1,caja=caja)
               for i,caja in enumerate(cajas)]
            return dict(metodo='Cuadrícula',filas=len(ys),columnas=len(xs),celdas=c,combinadas=[])
        metodo='base'
    if int(np.ptp(gris))<18:raise ValueError('La imagen no contiene una tabla legible.')
    from tablas_modelos import sesion_tabla
    from tablas_estructura import extraer
    resultado=extraer(imagen,sesion_tabla(metodo),precisa=(metodo=='base'))
    resultado['metodo']='Estructura precisa' if metodo=='base' else 'Estructura rápida'
    return resultado
