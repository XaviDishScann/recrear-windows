"""Funciones locales del taller de Recrear. Nunca reemplazan la entrada."""
from dataclasses import dataclass
from functools import lru_cache
from io import BytesIO
from pathlib import Path
import os
import numpy as np
from PIL import Image,ImageOps

@dataclass
class Resultado:
    mensaje:str
    ext:str=''
    datos:bytes=b''
    vista:Image.Image|None=None

def imagen(p,max_px=8000000):
    with Image.open(p) as im:
        if im.width*im.height>max_px or min(im.size)<8 or getattr(im,'n_frames',1)!=1:
            raise ValueError(f'Usa una sola imagen de 8 px de lado como mínimo y hasta {max_px:,} píxeles.')
        im=ImageOps.exif_transpose(im).convert('RGBA')
        lienzo=Image.new('RGB',im.size,'white')
        lienzo.paste(im,mask=im.getchannel('A'))
        return lienzo

def vector(mensaje,svg):
    from resvg_py import svg_to_bytes
    preview=Image.open(BytesIO(svg_to_bytes(svg_string=svg))).convert('RGBA')
    return Resultado(mensaje,'svg',svg.encode('utf8'),preview)

def raster(mensaje,im):
    b=BytesIO()
    im.save(b,format='PNG')
    return Resultado(mensaje,'png',b.getvalue(),im)

def silueta(paths,op):
    from siluetas import trazar
    im=imagen(paths[0],3000000)
    a=np.asarray(im.convert('L'))<op.get('umbral',160)
    if a.all() or not a.any():
        raise ValueError('El umbral no separa el dibujo del fondo.')
    if np.count_nonzero(np.diff(a,axis=0))+np.count_nonzero(np.diff(a,axis=1))>450000:
        raise ValueError('El recorte tiene demasiados bordes para un trazado binario.')
    svg,(n,m,e,topo)=trazar(a)
    return vector(f'{n:,} puntos → {m:,} nodos. {e} diferencias en la máscara binaria a tamaño real. '
                  f'{topo[0]} componentes y {topo[1]-1} huecos. El color y los tonos se descartan.',svg)

@lru_cache(1)
def cargar_ocr():
    from lectura import motor
    return motor()

def simetria(paths,op):
    from simetria import localizar
    import math
    im=imagen(paths[0])
    res=localizar(np.asarray(im.convert('L')))
    if res is None:raise ValueError('No se halló un orden rotacional estable. Prueba a recortar alrededor del motivo.')
    x,y,n=res
    # OpenCV localiza centros de píxel enteros, SVG mide desde el borde.
    x,y=x+.5,y+.5
    w,h=im.size
    r=min(x,y,w-x,h-y)*.97
    lineas=''.join(f'<path id="eje-{k+1}" d="M{x:.4f} {y:.4f}L{x+r*math.cos(k*math.tau/n):.4f} '
                   f'{y+r*math.sin(k*math.tau/n):.4f}"/>' for k in range(n))
    svg=(f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}">'
         f'<g id="guias" fill="none" stroke="#009782" stroke-width="{max(1,r/220):.2f}">'
         f'{lineas}<circle cx="{x:.4f}" cy="{y:.4f}" r="{r:.4f}"/></g></svg>')
    v=vector(f'{n} sectores de {360/n:.3f}°. Centro desde el borde superior izquierdo en '
             f'({x:.2f}, {y:.2f}) px. El SVG contiene solo las guías editables.',svg)
    im.paste(v.vista,mask=v.vista.getchannel('A'))
    v.vista=im
    return v

def rectificar(paths,op):
    from rectificar import mapa,aplicar
    import cv2
    im=imagen(paths[0])
    puntos=np.array(op.get('puntos',[]),dtype=np.float32)
    if puntos.shape!=(4,2) or not cv2.isContourConvex(puntos) or cv2.contourArea(puntos,oriented=True)<100:
        raise ValueError('Marca cuatro esquinas distintas en sentido horario, comenzando por arriba a la izquierda.')
    lados=np.linalg.norm(puntos-np.roll(puntos,1,axis=0),axis=1)
    w,h=round(max(lados[1::2]))+1,round(max(lados[::2]))+1
    if min(h,w)<12 or w*h>8000000:
        raise ValueError('El rectángulo es demasiado pequeño o grande.')
    destino=np.float32([[0,0],[w-1,0],[w-1,h-1],[0,h-1]])
    f=mapa(destino,puntos)
    salida=aplicar(np.array(im),f,w,h)
    return raster(f'Plano rectificado a {w} × {h} px. Se estimó la proporción usando los lados visibles más largos. '
                  'La rectificación interpola los píxeles.',Image.fromarray(salida))

def tabla(paths,op):
    from tablas import analizar_tabla
    from openpyxl import Workbook
    from openpyxl.styles import Font,PatternFill,Border,Side
    from PIL import ImageDraw
    im=imagen(paths[0])
    a=np.asarray(im.convert('L'))
    estructura=analizar_tabla(im,op.get('metodo_tabla','auto'))
    celdas=estructura['celdas']
    if not celdas or any(r<=x or b<=y for x,y,r,b in (z['caja'] for z in celdas)):
        raise ValueError('No pude aislar las celdas. Recorta una sola tabla y usa «Estructura precisa».')
    solo=op.get('solo_estructura',False)
    if not solo:
        from lectura import leer
        m,dic,fuentes=cargar_ocr()
    dibujo=ImageDraw.Draw(im)
    libro=Workbook()
    hoja=libro.active
    hoja.title='Lectura provisional'
    registro=libro.create_sheet('Revisar')
    registro.append(['Celda','Directa','Propuesta','Otras lecturas','X','Y','Ancho','Alto','Filas','Columnas'])
    for c in registro[1]:
        c.font=Font(bold=True,color='FFFFFF')
        c.fill=PatternFill('solid',fgColor='18304C')
    def literal(celda,texto):
        celda.value=texto
        celda.data_type='s'
        celda.number_format='@'
    porcentajes=op.get('porcentajes',False) and not solo
    if porcentajes:
        from porcentajes import revisar
    pendientes=ajustes=0
    linea=Side(style='thin',color='9FADB4')
    borde=Border(left=linea,right=linea,top=linea,bottom=linea)
    for region in celdas:
        x,y,r,b=region['caja']
        f,j=region['fila']+1,region['columna']+1
        nf,nc=region['filas'],region['columnas']
        original,s,variantes='','',[]
        if not solo:
            recorte=a[y:b,x:r]
            original,s,variantes=leer(m,dic,recorte,fuentes)
        marcar=not solo and (not s or s!=original)
        if porcentajes and not marcar and s.endswith('%'):
            s=revisar(recorte,s,variantes)
        ajuste=not marcar and s!=original
        c=hoja.cell(f,j)
        if not solo:literal(c,s)
        c.border=borde
        if nf>1 or nc>1:
            hoja.merge_cells(start_row=f,start_column=j,end_row=f+nf-1,end_column=j+nc-1)
        hoja.column_dimensions[c.column_letter].width=24
        if marcar:
            c.fill=PatternFill('solid',fgColor='FFE7AD')
            pendientes+=1
        elif ajuste:
            c.fill=PatternFill('solid',fgColor='CFE8FF')
            ajustes+=1
        registro.append([c.coordinate,None,None,None,x,y,r-x,b-y,nf,nc])
        if not solo:
            for indice,t in enumerate([original,s,' · '.join(v for v in variantes if v!=s)],2):
                literal(registro.cell(registro.max_row,indice),t)
        dibujo.rectangle((x,y,r-1,b-1),outline='#cd6400' if marcar else '#1c70bb' if ajuste else '#108578')
    registro.freeze_panes='A2'
    for col,w in [('A',11),('B',25),('C',25),('D',60)]:registro.column_dimensions[col].width=w
    buf=BytesIO()
    libro.save(buf)
    nota_estructura=(f"{estructura['metodo']} · {estructura['filas']} filas × {estructura['columnas']} columnas. "
                     f"{len(estructura['combinadas'])} celdas combinadas. ")
    if solo:
        return Resultado(nota_estructura+'Se exportan celdas vacías. Verifica sus límites en «Revisar».',
                         'xlsx',buf.getvalue(),im)
    nota=f'En azul, {ajustes} ajustes de porcentajes. Consulta la lectura directa en «Revisar». ' if porcentajes else ''
    return Resultado(nota_estructura+f'{pendientes} cambios o vacíos en amarillo. {nota}'
                      'Revisa también las demás lecturas. Se guardan como texto, sin convertir cifras.', 'xlsx',buf.getvalue(),im)

def fuente(paths,op):
    from pistas_tipograficas import pista
    from galeria import ROOT,firma,archivos,aceptar,banco,comparar,refinar
    from galeria_ampliada import Banco
    from PIL import ImageFont
    import json
    textos=op['textos'][:len(paths)]
    if len(textos)!=len(paths) or not all(s.strip() and len(s)<=60 for s in textos):
        raise ValueError('Transcribe cada recorte en su campo. Máximo 60 caracteres.')
    ampliado=op.get('ampliado',True) and (ROOT/'salida'/'catalogo-fuentes'/'abiertas'/'indice.json').is_file()
    windows=op.get('sistema',True)
    sistema=('autores' if windows else 'abiertas') if ampliado else windows
    imgs=[imagen(p,2000000) for p in paths[:2]]
    def muestra(im):
        gris=im.convert('L')
        if len(paths)==1:gris.thumbnail((800,72),Image.Resampling.LANCZOS)
        firma(gris)  # Comprobar contraste antes de preparar miles de plantillas.
        return gris
    muestras=[muestra(im) for im in imgs]
    def contrastar():
        lineas=textos[:len(imgs)]
        if not ampliado:
            firmas=list(map(firma,muestras))
            base=banco(lineas,sistema)
            orden=comparar(firmas,base)
            return refinar(muestras,lineas,orden,firmas,sistema),len(base)
        catalogo=Banco(lineas,sistema)
        if len(muestras)==1:
            from fuentes_unica import identificar
            from fuentes_confirmar import confirmar
            base=identificar(catalogo,muestras[0])
            # El corrector de redondeos presupone una palabra continua.
            # En líneas espaciadas se conserva la comprobación rígida.
            if any(c.isspace() for c in lineas[0]):
                return base,len(catalogo.nombres)
            return confirmar(catalogo,muestras[0],base),len(catalogo.nombres)
        return catalogo.buscar(muestras),len(catalogo.nombres)
    opciones,total=contrastar()
    detalle='Un solo recorte. Comprueba otra línea antes de decidir. ' if len(paths)==1 else ''
    if len(paths)==3:
        if aceptar(opciones):
            detalle='Bastaron los dos primeros recortes. '
        else:
            imgs.append(imagen(paths[2],2000000))
            muestras.append(muestra(imgs[-1]))
            opciones,total=contrastar()
            detalle='Se usaron los tres recortes. '
    if not opciones: raise ValueError('Sin candidatas con todos los caracteres. Revisa la transcripción y el idioma.')
    grupos=[]
    for d,n in opciones:
        if len(grupos)>=4 and abs(grupos[-1][0]-d)>=1e-6:break
        ruta=archivos(sistema)[n]
        if ruta.suffix.lower()=='.woff2':
            ficha=ruta.parent/'fuente.json' if ruta.name=='normal.woff2' else ruta.parent.parent/'metadata.json'
            nombre=json.loads(ficha.read_text(encoding='utf8'))['family']
        else:
            nombre=ImageFont.truetype(str(ruta),20).getname()[0]
        if grupos and abs(grupos[-1][0]-d)<1e-6:
            grupos[-1][1].append(nombre)
        else:
            grupos.append((d,[nombre]))
    if len(grupos[0][1])>1:
        aviso='Empate visual. Estas muestras no distinguen las primeras familias. '
    elif not aceptar(opciones):
        aviso='Identidad indeterminada. '
    else:
        aviso='Coincidencia visual sin confirmar. '
    res='   ·   '.join(f'{i+1}. {" / ".join(nombres)} ({d:.3f})' for i,(d,nombres) in enumerate(grupos[:4]))
    ayuda=pista(opciones,textos[:len(imgs)],sistema)
    origen='Catálogo ampliado' if ampliado else 'Catálogo base'
    if windows:origen+=' y Windows'
    if sistema=='autores' and len(archivos(sistema))>len(archivos('todas')):
        origen+=' con fuentes locales de autores'
    return Resultado(f'{aviso}{detalle}{origen} con {total} familias regulares. Se contrastaron {len(opciones)} finalistas. '
                     'Menor distancia indica mayor parecido. La familia puede faltar.\n'+res+
                     ('\n'+ayuda if ayuda else ''),vista=imgs[0])

def degradado(paths,op):
    from degradados import ajustar,svg
    from resvg_py import svg_to_bytes
    im=imagen(paths[0])
    reducido=im.resize((128,128),Image.Resampling.BOX)
    a=np.asarray(reducido)
    if np.ptp(a,axis=(0,1)).max()<5:raise ValueError('No hay transición de color suficiente.')
    resultados=[]
    for tipo in ('radial','linear'):
        try:
            p,c=ajustar(a,tipo)
            src=svg(tipo,p,c).replace('width="128" height="128"',f'width="{im.width}" height="{im.height}"')
            pred=Image.open(BytesIO(svg_to_bytes(svg_string=src))).convert('RGB')
            d=abs(np.asarray(pred).astype('int16')-np.asarray(im)).max(axis=2)
            resultados.append((d.mean(),np.percentile(d,95),d.max(),tipo,src,pred))
        except (ValueError,RuntimeError):continue
    if not resultados:raise ValueError('No se pudo ajustar un degradado de dos colores.')
    _,p95,maximo,tipo,src,pred=min(resultados,key=lambda t:t[0])
    if p95>3 or maximo>12:
        raise ValueError(f'Exceso de error de color (p95 {p95:.1f}, máximo {maximo}). Recorta solo el degradado.')
    nombre='lineal' if tipo=='linear' else 'radial'
    return Resultado(f'Degradado {nombre} editable. Error por canal sobre 255, p95 {p95:.1f}, máximo {maximo}.',
                     'svg',src.encode(),pred)

def trama(paths,op):
    from tramas import reticula,recuperar
    im=imagen(paths[0],800000)
    a=np.array(im)
    ok=np.ones(a.shape[:2],bool)
    abc=reticula(a,ok)
    if abc is None: raise ValueError('No hay evidencia suficiente de dos periodos de hasta 96 px.')
    rec,suf=recuperar(a,ok,abc)
    x,d,y=abc
    error=abs(rec.astype('int16')-a).max(axis=2)
    if not suf.all() or np.percentile(error,99)>8:
        raise ValueError('El patrón no se repite de forma suficientemente estable.')
    return raster(f'Celda de {x} × {y} px. Desplaza cada fila {d} px hacia la derecha. '
                  f'Error máximo {error.max()}/255 en la reconstrucción periódica.',Image.fromarray(rec[:y,:x]))

def fusion(paths,op):
    from fusion import fusionar
    tomas=[np.asarray(imagen(p,2000000).convert('L')) for p in paths]
    info=fusionar(tomas)
    if info is None:raise ValueError('No pude distinguir cuatro fases de medio píxel en estas tomas.')
    salida,_,n=info
    return raster(f'Fusión 2× en gris. Se descartaron {n:,} muestras por posible movimiento. '
                  'Comprueba los bordes antes de usar el resultado.',Image.fromarray(salida))

MODOS=[
    ('Silueta en SVG',1,silueta,'Separa tinta oscura de fondo claro. Comprueba todos los píxeles de la máscara al reabrir el SVG.'),
    ('Tabla editable',1,tabla,'Recorta una tabla con o sin líneas. Revisa las celdas combinadas y las lecturas antes de usar el Excel.'),
    ('Fuente por recortes',2,fuente,'Transcribe dos líneas de la misma fuente. En caso de duda puedes añadir una tercera con signos distintos.'),
    ('Degradado en SVG',1,degradado,'Selecciona un recorte opaco de un degradado lineal o radial de dos colores, sin texto ni bordes.'),
    ('Motivo repetido',1,trama,'Extrae una celda PNG a partir de un patrón plano. Admite filas desplazadas y periodos enteros de hasta 96 píxeles.'),
    ('Fusión de cuatro tomas',4,fusion,'Usa cuatro recortes del mismo tamaño con desfases de medio píxel. La primera toma fija el origen. Salida en gris.'),
    ('Simetría y guías',1,simetria,'Detecta el centro y el número de sectores. Comprueba las guías sobre el original y expórtalas como SVG.'),
    ('Rectificar perspectiva',1,rectificar,'Haz clic en las cuatro esquinas en sentido horario. Empieza por la superior izquierda. El quinto clic reinicia la selección.'),
    ('Fuente por un recorte',1,fuente,'Transcribe una línea breve respetando mayúsculas. Si tienes otra línea de la misma fuente usa Fuente por recortes.')
]

def procesar(modo,paths,op):
    _,cantidad,func,_=MODOS[modo]
    if func is fuente and cantidad==2 and len(paths)==3:cantidad=3
    if len(paths)!=cantidad or len(set(paths))!=cantidad:
        raise ValueError(f'Selecciona {cantidad} archivos diferentes.')
    return func(paths,op)

def guardar(resultado,path):
    destino=Path(path)
    if not resultado.ext or destino.suffix.lower()!='.'+resultado.ext:
        raise ValueError('La extensión no corresponde al resultado.')
    with destino.open('xb') as f:
        f.write(resultado.datos)
        f.flush()
        os.fsync(f.fileno())
