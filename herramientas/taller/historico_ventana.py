"""Lectura de láminas y páginas de libros. Guarda las transcripciones aparte."""
from pathlib import Path
import tkinter as tk
from tkinter import ttk,filedialog,scrolledtext
from concurrent.futures import ThreadPoolExecutor
from tempfile import TemporaryDirectory
from PIL import Image,ImageTk,ImageOps

from rutas import PROGRAMA, SALIDA
DATOS=SALIDA/'recursos/bhl'
IDIOMAS={'Español':'spa','Inglés':'eng','Francés':'fra','Alemán':'deu','Latín':'lat',
         'Francés y alemán':'fra+deu','Español e inglés':'spa+eng'}
MODOS=['Tres lecturas','Rápida','Archivo con IA','Índices y cifras','Libros e índices']
VISTAS={'papel':'Fondo uniforme','pequena':'Escala reducida','fina':'Trazos finos','':'Original'}

def transcribir(ruta,idioma,modo):
    from historico_ocr import leer
    from historico_consenso import consenso
    with Image.open(ruta) as im:
        if getattr(im,'n_frames',1)>1:raise ValueError('Elige una imagen de una sola página.')
        nativa=im.format in {'WEBP','PNG','JPEG'} and im.mode in {'RGB','L'} and im.getexif().get(274,1)==1 and 'transparency' not in im.info
        im=ImageOps.exif_transpose(im)
        if 'A' in im.getbands() or 'transparency' in im.info:
            rgba=im.convert('RGBA')
            im=Image.new('RGB',im.size,'white')
            im.paste(rgba,mask=rgba.getchannel('A'))
        if modo==MODOS[2]:
            from pdf_vision import leer_imagen
            r=leer_imagen(im.convert('RGB'))
            if not r.get('texto'):raise ValueError('El lector de IA no recuperó texto.')
            aviso='Lectura parcial. ' if r.get('terminacion')!='stop' else ''
            return {'Archivo con IA':r['texto']},aviso+'La IA puede omitir o inventar palabras. Verifica el original.'
        vistas={}
        with TemporaryDirectory(prefix='recrear-lectura-') as t:
            img=Path(t)/'original.png'
            if nativa:
                img=img.with_suffix(ruta.suffix)
                img.write_bytes(ruta.read_bytes())
            else:im.convert('RGB').save(img,compress_level=1)
            filtros=['papel','pequena','fina']
            automatico=modo=='Libros e índices'
            por_filas=modo=='Índices y cifras'
            for filtro in (['']+filtros if automatico else filtros if modo==MODOS[0] else ['']):
                r=leer(img,DATOS/'tessdata',PROGRAMA/'LeerPagina.exe',idioma,filtro)
                vistas[VISTAS[filtro]]=r['texto']
                if automatico and not filtro:
                    from historico_filas import usar_filas
                    por_filas=usar_filas(r['texto'])
                    if por_filas:break
        if por_filas:
            from historico_filas import palabras,ordenar,dos_columnas
            v,_=palabras(im,idioma,3)
            if v:
                doble=dos_columnas(v,im.width)
                primera,segunda=('Dos columnas','Una columna') if doble else ('Una columna','Dos columnas')
                return {primera:ordenar(v,im.width,doble),segunda:ordenar(v,im.width,not doble),**vistas},(
                    'Compara las columnas con la lectura original. Comprueba que cada cifra coincide con su fila.')
    if not any(v.strip() for v in vistas.values()):raise ValueError('La página quedó en blanco. Prueba otro modo o idioma.')
    if len(vistas)>=3:
        candidatas=[vistas[VISTAS[k]] for k in filtros]
        n=sum(bool(s.strip()) for s in candidatas)
        resumen=consenso(candidatas)
        nota='Puedes comparar las tres versiones en el menú Lectura.' if n==3 else f'Solo {n} de las tres vistas tienen texto. Revisa las omisiones.'
        if resumen:return {'Consenso':resumen,**vistas},nota
        return vistas,'El consenso quedó en blanco. Revisa la lectura original.'
    return vistas,'Comprueba signos, columnas y números en el original.'

def guardar(destino,texto):
    if not texto.strip():raise ValueError('La lectura está vacía.')
    with Path(destino).open('x',encoding='utf8') as f:f.write(texto)

class Ventana:
    def __init__(self,app):
        self.app=app
        app.title('Recrear  ·  Páginas históricas')
        app.geometry('1050x736')
        app.minsize(820,510)
        self.ruta=None
        self.pool=ThreadPoolExecutor(max_workers=1)
        self.estado=tk.StringVar(value='Abre una imagen de una página. El procesamiento se realiza en este equipo.')
        barra=ttk.Frame(app,padding=(16,14))
        barra.pack(fill='x')
        self.abrir=ttk.Button(barra,text='Abrir imagen…',command=self.elegir)
        self.abrir.pack(side='left')
        def menu(nombre,opciones,ancho):
            ttk.Label(barra,text=nombre).pack(side='left',padx=(14,5))
            c=ttk.Combobox(barra,values=opciones,state='readonly',width=ancho)
            c.current(0)
            c.pack(side='left')
            return c
        self.idioma=menu('Idioma',list(IDIOMAS),17)
        self.modo=menu('Modo',MODOS,16)
        self.modo.set('Libros e índices')
        self.modo.bind('<<ComboboxSelected>>',self.configurar)
        self.leer=ttk.Button(barra,text='Leer página',command=self.procesar,state='disabled')
        self.leer.pack(side='left',padx=12)
        self.salvar=ttk.Button(barra,text='Guardar TXT…',command=self.exportar,state='disabled')
        self.salvar.pack(side='right')
        ttk.Separator(app).pack(fill='x')
        ttk.Label(app,textvariable=self.estado,padding=(16,10),wraplength=790).pack(side='bottom',fill='x')
        panel=ttk.Panedwindow(app,orient='horizontal')
        panel.pack(fill='both',expand=True,padx=16,pady=6)
        self.previa=tk.Canvas(panel,bg='#edf1f5',highlightthickness=0,width=450)
        self.previa.bind('<Configure>',self.mostrar)
        self.previa.bind('<MouseWheel>',self.ampliar)
        self.previa.bind('<ButtonPress-1>',self.iniciar_arrastre)
        self.previa.bind('<B1-Motion>',self.arrastrar)
        self.previa.bind('<Double-Button-1>',self.ajustar)
        self.previa.config(cursor='hand2')
        self.zoom=1.
        self.centro=(.5,.5)
        self.arranque=None
        panel.add(self.previa,weight=1)
        der=ttk.Frame(panel,padding=(10,0,0,0))
        panel.add(der,weight=1)
        ttk.Label(der,text='Lectura   ·   Rueda para ampliar, doble clic para ajustar').pack(anchor='w')
        self.vista=ttk.Combobox(der,state='disabled',width=25)
        self.vista.pack(fill='x',pady=5)
        self.vista.bind('<<ComboboxSelected>>',self.actualizar)
        self.texto=scrolledtext.ScrolledText(der,wrap='word',font=('Segoe UI',11),width=40,padx=10,pady=8,bd=1,state='disabled')
        self.texto.pack(fill='both',expand=True)
        self.lecturas={}
        self.foto=None
        app.protocol('WM_DELETE_WINDOW',self.cerrar)

    def configurar(self,*_):
        self.idioma.config(state='disabled' if self.modo.get()==MODOS[2] else 'readonly')

    def cerrar(self):
        self.pool.shutdown(wait=False,cancel_futures=True)
        self.app.destroy()

    def elegir(self):
        p=filedialog.askopenfilename(parent=self.app,filetypes=[('Imagen','*.png *.jpeg *.jpg *.webp *.tiff *.tif *.bmp')])
        if p:self.cargar(Path(p))

    def cargar(self,ruta):
        try:
            with Image.open(ruta) as im:
                self.foto=ImageOps.exif_transpose(im).convert('RGB')
        except Exception as e:
            self.estado.set('No se pudo abrir. '+str(e)[:120])
            return
        self.ruta=ruta
        self.ajustar()
        self.leer.config(state='normal')
        self.lecturas={}
        self.vista.config(values=[],state='disabled')
        self.vista.set('')
        self.actualizar()
        self.estado.set(ruta.name+'  ·  Selecciona el idioma y pulsa Leer página.')

    def ajustar(self,*_):
        self.zoom=1.
        self.centro=(.5,.5)
        self.mostrar()

    def escala(self):
        a=max(1,self.previa.winfo_width()-10)
        b=max(1,self.previa.winfo_height()-10)
        return min(a/self.foto.width,b/self.foto.height)*self.zoom

    def ampliar(self,evento):
        if self.foto is None:return
        anterior=self.escala()
        self.zoom=max(1.,min(24.,self.zoom*(1.28 if evento.delta>0 else 1/1.28)))
        dx=evento.x-self.previa.winfo_width()*.5
        dy=evento.y-self.previa.winfo_height()*.5
        factor=1/anterior-1/self.escala()
        self.centro=(self.centro[0]+factor*dx/self.foto.width,self.centro[1]+factor*dy/self.foto.height)
        self.mostrar()

    def iniciar_arrastre(self,evento):
        self.arranque=(evento.x,evento.y,self.centro)

    def arrastrar(self,evento):
        if not self.arranque or self.foto is None:return
        x,y,(u,v)=self.arranque
        self.centro=u+(x-evento.x)/self.escala()/self.foto.width,v+(y-evento.y)/self.escala()/self.foto.height
        self.mostrar()

    def mostrar(self,*_):
        if self.foto is None:return
        a,b=self.previa.winfo_width(),self.previa.winfo_height()
        if min(a,b)<16:return
        s=self.escala()
        w,h=self.foto.size
        dx,dy=min(w,(a-10)/s),min(h,(b-10)/s)
        x=min(w-dx,max(0,w*self.centro[0]-dx/2))
        y=min(h-dy,max(0,h*self.centro[1]-dy/2))
        self.centro=((x+dx/2)/w,(y+dy/2)/h)
        recorte=(x,y,min(w,x+dx),min(h,y+dy))
        previa=self.foto.resize((max(1,round(dx*s)),max(1,round(dy*s))),Image.Resampling.BILINEAR,box=recorte)
        self.tkfoto=ImageTk.PhotoImage(previa)
        self.previa.delete('all')
        self.previa.create_image(a//2,b//2,image=self.tkfoto)

    def procesar(self):
        if not self.ruta:return
        self.estado.set('Leyendo la página…')
        for w in (self.abrir,self.leer,self.salvar,self.modo,self.idioma,self.vista):w.config(state='disabled')
        self.lecturas={}
        self.vista.set('')
        self.actualizar()
        self.futuro=self.pool.submit(transcribir,self.ruta,IDIOMAS[self.idioma.get()],self.modo.get())
        self.app.after(100,self.terminar)

    def terminar(self):
        if not self.futuro.done():
            self.app.after(100,self.terminar)
            return
        self.modo.config(state='readonly')
        self.configurar()
        self.abrir.config(state='normal')
        self.leer.config(state='normal')
        try:
            self.lecturas,nota=self.futuro.result()
            self.vista.config(values=list(self.lecturas),state='readonly')
            self.vista.current(0)
            self.actualizar()
            self.estado.set(nota)
        except Exception as e:self.estado.set(str(e)[:230])

    def actualizar(self,*_):
        s=self.lecturas.get(self.vista.get(),'')
        self.texto.config(state='normal')
        self.texto.delete('1.0','end')
        self.texto.insert('1.0',s)
        self.texto.config(state='disabled')
        self.salvar.config(state='normal' if s.strip() else 'disabled')

    def exportar(self):
        p=filedialog.asksaveasfilename(parent=self.app,filetypes=[('Texto','*.txt')],defaultextension='.txt',
                initialfile=self.ruta.stem+' - lectura.txt',confirmoverwrite=False)
        if not p:return
        try:
            guardar(p,self.lecturas[self.vista.get()])
            self.estado.set('Guardado en '+p)
        except FileExistsError:self.estado.set('Ya existe un archivo en esa ruta. Elige un nombre nuevo.')
        except Exception as e:self.estado.set(str(e)[:125])

if __name__=='__main__':
    app=tk.Tk()
    Ventana(app)
    app.mainloop()
