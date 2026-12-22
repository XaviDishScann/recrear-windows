"""Ventana local del lector de páginas, con exportación de texto separado."""
from pathlib import Path
from time import monotonic
import tkinter as tk
from tkinter import ttk, filedialog
from tkinter.scrolledtext import ScrolledText
from concurrent.futures import ThreadPoolExecutor

def extraer(ruta,indice,idioma,margenes,modo):
    from lectura_pdf import pagina
    if modo=='Archivo con IA':
        from pdf_vision import leer
        return leer(ruta,indice)
    if modo=='Letra pequeña':
        from pdf_renglones import leer
        return leer(ruta,indice,idioma)
    if modo=='Papel escaneado':
        from pdf_archivo import leer
        return leer(ruta,indice,idioma)
    r=pagina(ruta,indice,idioma,margenes if modo=='Diseño de página' else False,modo=='Orden del PDF')
    if modo=='Separar márgenes':
        import pymupdf
        from pdf_margenes import procesar
        with pymupdf.open(ruta) as doc:
            r=procesar(doc[indice],r)
            r['metodo']='márgenes separados'
    return r

class Lector:
    def __init__(self, root):
        self.root=root
        root.title('Recrear · Lectura de PDF')
        root.geometry('860x685')
        root.minsize(760,470)
        self.ruta=None
        self.worker=ThreadPoolExecutor(max_workers=1)
        self.pendiente=None
        self.resultado=None
        self.pagina=tk.StringVar(value='1')
        self.numero=tk.StringVar(value='')
        self.titulo=tk.StringVar(value='Elige un PDF para comenzar')
        self.estado=tk.StringVar(value='El texto extraído se guarda aparte. Revisa la lectura antes de usarla.')
        self.idioma=tk.StringVar(value='Español e inglés')
        self.modo=tk.StringVar(value='Diseño de página')
        self.margen=tk.BooleanVar(value=False)
        cont=ttk.Frame(root,padding=18)
        cont.pack(fill='both',expand=True)
        cab=ttk.Frame(cont)
        cab.pack(fill='x')
        self.abrir=ttk.Button(cab,text='Abrir PDF…',command=self.elegir)
        self.abrir.pack(side='right',ipady=5,padx=(8,0))
        ttk.Label(cab,textvariable=self.titulo,font=('Segoe UI Semibold',15),foreground='#142e42').pack(side='left',fill='x',expand=True)
        fila=ttk.Frame(cont)
        fila.pack(fill='x',pady=(14,6))
        ttk.Label(fila,text='Página').pack(side='left')
        self.indice=ttk.Spinbox(fila,textvariable=self.pagina,width=6,from_=1,to=1)
        self.indice.pack(side='left',padx=6)
        ttk.Label(fila,textvariable=self.numero).pack(side='left')
        self.orden=ttk.Combobox(fila,values=['Diseño de página','Orden del PDF','Separar márgenes','Letra pequeña','Papel escaneado','Archivo con IA'],width=19,textvariable=self.modo,state='readonly')
        self.orden.pack(side='left',padx=(16,8))
        self.lengua=ttk.Combobox(fila,values=['Español e inglés','Español','Inglés'],width=17,textvariable=self.idioma,state='readonly')
        self.lengua.pack(side='left',padx=(0,8))
        self.leer=ttk.Button(fila,text='Leer página',command=self.procesar,state='disabled')
        self.leer.pack(side='right',ipady=3)
        self.incluir=ttk.Checkbutton(cont,text='Incluir encabezado y pie al analizar el diseño',variable=self.margen)
        self.incluir.pack(anchor='w',pady=(0,7))
        self.guia=tk.StringVar()
        self.modo.trace_add('write',self.guia_modo)
        self.guia_modo()
        ttk.Label(cont,textvariable=self.guia,foreground='#465869',wraplength=700).pack(anchor='w',pady=(0,9))
        self.texto=ScrolledText(cont,font=('Segoe UI',12),wrap='word',pady=15,padx=15,bg='white',fg='#132d41',relief='flat',state='disabled')
        self.texto.pack(fill='both',expand=True)
        acciones=ttk.Frame(cont)
        acciones.pack(side='bottom',fill='x',pady=(9,0))
        self.guardar=ttk.Button(acciones,text='Guardar TXT…',command=self.exportar,state='disabled')
        self.guardar.pack(side='right',ipady=4)
        self.copiar=ttk.Button(acciones,text='Copiar texto',command=self.portapapeles,state='disabled')
        self.copiar.pack(side='right',ipady=4,padx=6)
        ttk.Label(acciones,textvariable=self.estado,wraplength=474,foreground='#0c6059').pack(side='left',fill='x',expand=True)
        root.protocol('WM_DELETE_WINDOW',self.cerrar)

    def guia_modo(self,*_):
        self.guia.set({
            'Diseño de página':'Ordena bloques de texto y utiliza OCR si la página es un escaneo.',
            'Orden del PDF':'Sigue el orden interno del texto nativo, incluidos sus márgenes.',
            'Separar márgenes':'Detecta encabezados y pies en la imagen de la página y los excluye de la lectura. Revisa las omisiones.',
            'Letra pequeña':'Prefiere el texto nativo. En escaneos en inglés usa un modelo adicional por renglones.',
            'Papel escaneado':'Corrige la inclinación y compensa las sombras antes del OCR. Puede perder detalles de manuscritos.',
            'Archivo con IA':'GLM-OCR local para manuscritos y mecanografiados. Detecta el idioma. Puede inventar palabras u omitir líneas. Contrasta nombres y cifras con el original.'
        }[self.modo.get()])
        self.incluir.state(['!disabled' if self.modo.get()=='Diseño de página' and not self.pendiente else 'disabled'])
        self.lengua.state(['disabled' if self.modo.get()=='Archivo con IA' or self.pendiente else '!disabled'])

    def elegir(self):
        p=filedialog.askopenfilename(filetypes=[('PDF','*.pdf')])
        if p:
            self.ruta=Path(p)
            self.pagina.set('1')
            self.numero.set('')
            self.procesar()

    def procesar(self):
        if self.pendiente or not self.ruta:return
        try:
            i=int(self.pagina.get())-1
            if i<0:raise ValueError()
        except ValueError:
            self.estado.set('Indica un número de página válido.')
            return
        lang={'Español':'spa','Inglés':'eng','Español e inglés':'spa+eng'}[self.idioma.get()]
        self.resultado=None
        self.texto.configure(state='normal')
        self.texto.delete('1.0','end')
        self.texto.configure(state='disabled')
        self.estado.set('Leyendo la página en este equipo…')
        self.inicio=monotonic()
        self.segundos=0
        self.titulo.set(self.ruta.name)
        for w in (self.leer,self.abrir,self.guardar,self.copiar,self.indice,self.orden,self.lengua,self.incluir):w.state(['disabled'])
        self.pendiente=self.worker.submit(extraer,self.ruta,i,lang,self.margen.get(),self.modo.get())
        self.root.after(90,self.recibir)

    def recibir(self):
        if not self.pendiente.done():
            segundos=int(monotonic()-self.inicio)
            if self.modo.get()=='Archivo con IA' and segundos>self.segundos:
                self.segundos=segundos
                self.estado.set(f'Analizando en este equipo · {segundos} s. Si hay repeticiones se releerá por secciones.')
            self.root.after(90,self.recibir)
            return
        try:
            r=self.pendiente.result()
            self.resultado=r
            self.numero.set('de '+str(r['paginas']))
            self.indice.configure(to=r['paginas'])
            self.texto.configure(state='normal')
            self.texto.insert('1.0',r['texto'])
            self.texto.configure(state='disabled')
            if r['texto']:
                self.estado.set(f"Página {r['pagina']} · {r['metodo']} · {len(r['texto']):,} caracteres")
                self.guardar.state(['!disabled'])
                self.copiar.state(['!disabled'])
            else:self.estado.set('No se reconoció texto en esta página.')
        except Exception as ex:self.estado.set('No se pudo leer la página. '+str(ex)[:140])
        finally:
            self.pendiente=None
            for w in (self.leer,self.abrir,self.indice,self.orden,self.lengua,self.incluir):w.state(['!disabled'])
            self.guia_modo()

    def portapapeles(self):
        self.root.clipboard_clear()
        self.root.clipboard_append(self.resultado['texto'])
        self.estado.set('Texto copiado.')

    def escribir(self,p):
        with open(p,'x',encoding='utf-8',newline='\n') as f:f.write(self.resultado['texto']+'\n')

    def exportar(self):
        p=filedialog.asksaveasfilename(filetypes=[('Texto UTF-8','*.txt')],defaultextension='.txt',
            initialfile=f"{self.ruta.stem}-p{self.resultado['pagina']}.txt")
        if not p:return
        try:self.escribir(p)
        except FileExistsError:self.estado.set('Ya existe. Elige un nombre nuevo.')
        except OSError as ex:self.estado.set(str(ex))
        else:self.estado.set('Guardado en '+p)

    def cerrar(self):
        self.worker.shutdown(wait=False,cancel_futures=True)
        self.root.destroy()

if __name__=='__main__':
    r=tk.Tk()
    Lector(r)
    r.mainloop()
