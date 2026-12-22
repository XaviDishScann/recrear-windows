"""Taller de Recrear. Interfaz opcional sin red."""
import tkinter as tk
from tkinter import ttk,filedialog,messagebox
from pathlib import Path
import queue,threading
from PIL import Image,ImageTk,ImageDraw
from taller import MODOS,procesar,guardar,imagen,fuente

AZUL='#112b46'
VERDE='#086e64'
PAPEL='#f4f7fa'
class Taller:
    def __init__(self,ventana):
        self.v=ventana
        self.v.title('Recrear  ·  Taller local')
        self.v.minsize(850,575)
        self.v.geometry('980x650')
        self.v.configure(bg=PAPEL)
        self.paths=[]
        self.resultado=None
        self.ocupado=False
        self.cola=queue.Queue()
        self.textos=[tk.StringVar() for _ in range(3)]
        self.umbral=tk.IntVar(value=160)
        self.sistema=tk.BooleanVar(value=True)
        self.hay_catalogo=(Path(__file__).resolve().parents[2]/'salida'/'catalogo-fuentes'/'abiertas'/'indice.json').is_file()
        self.ampliado=tk.BooleanVar(value=self.hay_catalogo)
        self.porcentajes=tk.BooleanVar(value=False)
        self.solo_estructura=tk.BooleanVar(value=False)
        self.opciones_tabla={'Automático':'auto','Estructura precisa':'base',
                             'Estructura rápida':'small','Solo cuadrícula':'rejilla'}
        self.metodo_tabla=tk.StringVar(value='Automático')
        estilo=ttk.Style()
        estilo.theme_use('clam')
        estilo.configure('TButton',font=('Segoe UI',10),padding=8)
        estilo.configure('Accion.TButton',background=VERDE,foreground='white',borderwidth=0,
                         font=('Segoe UI Semibold',10),padding=11)
        estilo.map('Accion.TButton',background=[('disabled','#afbfca'),('active','#005549')])
        estilo.configure('TCombobox',padding=6,font=('Segoe UI',10))
        estilo.configure('TEntry',padding=5)
        cabecera=tk.Frame(ventana,bg=AZUL,padx=22,pady=13)
        cabecera.pack(fill='x')
        tk.Label(cabecera,text='Recrear',fg='white',bg=AZUL,font=('Segoe UI Semibold',17)).pack(side='left')
        tk.Label(cabecera,text='  /  Taller local',fg='#cbe3f3',bg=AZUL,font=('Segoe UI',13)).pack(side='left')
        tk.Label(cabecera,text='Experimental   ·   sin conexión',fg='#a7dfd7',bg=AZUL,font=('Segoe UI',10)).pack(side='right')
        izq=tk.Frame(ventana,bg='white',padx=21,pady=17,width=335)
        izq.pack(side='left',fill='y')
        izq.pack_propagate(False)
        def label(parent,txt,negrita=False):
            return tk.Label(parent,text=txt,bg=parent.cget('bg'),fg=AZUL,anchor='w',justify='left',
                            wraplength=290,font=('Segoe UI Semibold' if negrita else 'Segoe UI',10))
        label(izq,'Herramienta',True).pack(fill='x',pady=(0,6))
        self.sel=ttk.Combobox(izq,values=[m[0] for m in MODOS],state='readonly',font=('Segoe UI',11))
        self.sel.pack(fill='x')
        self.sel.bind('<<ComboboxSelected>>',self.cambiar)
        self.desc=label(izq,'')
        self.desc.pack(fill='x',pady=(10,14))
        self.boton=ttk.Button(izq,text='Seleccionar archivo…',command=self.elegir)
        self.boton.pack(fill='x',pady=(8,3))
        self.archivos=label(izq,'')
        self.archivos.pack(fill='x')
        self.param=tk.Frame(izq,bg='white')
        self.param.pack(fill='x')
        self.accion=ttk.Button(izq,text='Procesar',command=self.ejecutar,style='Accion.TButton')
        self.accion.pack(fill='x',pady=(12,5))
        self.exportar=ttk.Button(izq,text='Guardar copia…',command=self.guardar)
        self.exportar.pack(fill='x')
        der=tk.Frame(ventana,bg=PAPEL,padx=19,pady=15)
        der.pack(side='left',fill='both',expand=True)
        menu=tk.Frame(der,bg=PAPEL)
        menu.pack(fill='x',pady=(0,10))
        self.antes=ttk.Button(menu,text='Entrada',command=lambda:self.mostrar(False))
        self.antes.pack(side='left')
        self.despues=ttk.Button(menu,text='Resultado',command=lambda:self.mostrar(True))
        self.despues.pack(side='left',padx=5)
        self.estado=tk.Label(der,text='',fg=AZUL,bg=PAPEL,wraplength=480,anchor='nw',justify='left',font=('Segoe UI',10))
        self.estado.pack(side='bottom',fill='x',pady=(12,0))
        self.lienzo=tk.Label(der,bg='white',fg='#556e81',font=('Segoe UI',11),text='Selecciona una imagen para empezar')
        self.lienzo.pack(fill='both',expand=True)
        self.lienzo.bind('<Button-1>',self.marcar)
        self.redimension=None
        self.lienzo.bind('<Configure>',self.al_cambiar_tamano)
        self.sel.current(0)
        self.cambiar()
        for var in self.textos:var.trace_add('write',lambda *_:self.invalidar())
        self.v.protocol('WM_DELETE_WINDOW',self.v.destroy)

    def cambiar(self,event=None):
        self.paths=[]
        self.puntos=[]
        self.resultado=None
        for t in self.textos:t.set('')
        self.lienzo.config(image='',text='Selecciona una imagen para empezar')
        self.archivos.config(text='')
        self.estado.config(text='Se trabaja sobre copias. El archivo original queda intacto.')
        modo=self.sel.current()
        _,n,func,texto=MODOS[modo]
        self.desc.config(text=texto)
        self.boton.config(text='Elegir imagen…' if n==1 else f'Elegir {n} imágenes en orden…')
        for w in self.param.winfo_children():w.destroy()
        self.param.pack_forget()
        if modo in (0,1) or func is fuente:self.param.pack(fill='x',before=self.accion)
        if modo==0:
            tk.Label(self.param,text='Umbral de tinta',bg='white',fg=AZUL).pack(anchor='w',pady=(7,0))
            tk.Scale(self.param,from_=1,to=255,variable=self.umbral,orient=tk.HORIZONTAL,bg='white',
                     highlightthickness=0,command=lambda _:self.invalidar()).pack(fill='x')
        if modo==1:
            self.elegir_tabla=ttk.Combobox(self.param,values=list(self.opciones_tabla),
                                          textvariable=self.metodo_tabla,state='readonly')
            self.elegir_tabla.pack(fill='x',pady=(5,0))
            self.elegir_tabla.bind('<<ComboboxSelected>>',lambda _:self.invalidar())
            def cambiar_tabla():
                self.invalidar()
                self.botones()
            ttk.Checkbutton(self.param,text='Solo estructura, sin leer texto',variable=self.solo_estructura,
                            command=cambiar_tabla).pack(fill='x',pady=(5,0))
            self.afinar_tabla=ttk.Checkbutton(self.param,text='Afinar porcentajes (experimental)',
                                             variable=self.porcentajes,command=self.invalidar)
            self.afinar_tabla.pack(fill='x',pady=(5,0))
        if func is fuente:
            self.origenes=tk.Frame(self.param,bg='white')
            self.origenes.pack(fill='x',pady=(5,0))
            ttk.Checkbutton(self.origenes,text='Incluir Windows',variable=self.sistema,
                            command=self.invalidar).pack(side='left')
            if self.hay_catalogo:
                ttk.Checkbutton(self.origenes,text='Ampliar catálogo',variable=self.ampliado,
                                command=self.invalidar).pack(side='right')
            self.campos=[]
            for i,t in enumerate(self.textos):
                fila=tk.Frame(self.param,bg='white')
                tk.Label(fila,text=f'Texto {i+1}',bg='white',fg=AZUL).pack(side='left',padx=(0,6))
                e=ttk.Entry(fila,textvariable=t)
                e.pack(side='left',fill='x',expand=True)
                if i<n:fila.pack(fill='x',pady=(3,0))
                self.campos.append((fila,e))
            self.tercero=ttk.Button(self.param,text='Añadir tercer recorte…',command=self.alternar_tercero)
            if n==2:self.tercero.pack(fill='x',pady=(4,0))
            self.exportar.pack_forget()
        else:
            self.exportar.pack(fill='x')
        self.botones()

    def invalidar(self):
        if self.resultado and not self.ocupado:
            self.resultado=None
            self.estado.config(text='Ajustes modificados. Pulsa Procesar para actualizar.')
            self.mostrar(False)
            self.botones()

    def botones(self):
        def activar(b,si):b.configure(state='normal' if si else 'disabled')
        self.sel.configure(state='disabled' if self.ocupado else 'readonly')
        activar(self.boton,not self.ocupado)
        activar(self.accion,self.paths and not self.ocupado)
        activar(self.antes,bool(self.paths))
        activar(self.despues,self.resultado and self.resultado.vista)
        activar(self.exportar,self.resultado and self.resultado.ext and not self.ocupado)
        for w in self.param.winfo_children():
            if isinstance(w,(tk.Scale,ttk.Entry,ttk.Checkbutton)):activar(w,not self.ocupado)
        if self.sel.current()==1:
            self.elegir_tabla.configure(state='disabled' if self.ocupado else 'readonly')
            activar(self.afinar_tabla,not self.ocupado and not self.solo_estructura.get())
        if MODOS[self.sel.current()][2] is fuente:
            for _,e in self.campos:activar(e,not self.ocupado)
            for w in self.origenes.winfo_children():activar(w,not self.ocupado)
            activar(self.tercero,bool(self.paths) and not self.ocupado)

    def alternar_tercero(self):
        if self.ocupado or self.sel.current()!=2 or len(self.paths) not in (2,3):return
        rutas=list(self.paths[:2])
        if len(self.paths)==2:
            p=filedialog.askopenfilename(title='Tercer recorte de la misma fuente',
                                         filetypes=[('Imágenes','*.png *.jpg *.jpeg *.webp *.bmp *.tif *.tiff')])
            if not p:return
            if Path(p) in rutas:
                self.estado.config(text='Selecciona un tercer recorte diferente.')
                return
            rutas.append(Path(p))
        self.cargar(rutas)

    def elegir(self):
        n=MODOS[self.sel.current()][1]
        rutas=[]
        for i in range(n):
            p=filedialog.askopenfilename(title=f'Imagen {i+1} de {n}',filetypes=[('Imágenes','*.png *.jpg *.jpeg *.webp *.bmp *.tif *.tiff')])
            if not p:return
            rutas.append(Path(p))
        self.cargar(rutas)

    def cargar(self,rutas):
        try:self.entrada=imagen(rutas[0])
        except Exception as ex:
            self.estado.config(text=str(ex))
            return
        if MODOS[self.sel.current()][2] is fuente:
            for i,t in enumerate(self.textos):
                if i>=len(rutas) or i>=len(self.paths) or rutas[i]!=self.paths[i]:t.set('')
            if len(rutas)==3:
                self.campos[2][0].pack(fill='x',pady=(3,0),before=self.tercero)
                self.tercero.config(text='Quitar tercer recorte')
            else:
                self.campos[2][0].pack_forget()
                self.tercero.config(text='Añadir tercer recorte…')
        self.paths=rutas
        self.puntos=[]
        self.resultado=None
        self.archivos.config(text='\n'.join(f'{i+1}. '+(p.name if len(p.name)<25 else p.name[:15]+'…'+p.name[-8:]) for i,p in enumerate(rutas)))
        self.estado.config(text=f'Primera imagen de {self.entrada.width} × {self.entrada.height} píxeles.')
        self.botones()
        self.mostrar(False)

    def al_cambiar_tamano(self,event):
        if self.redimension:self.v.after_cancel(self.redimension)
        def redibujar():
            self.redimension=None
            if self.paths:self.mostrar(self.ver_resultado and bool(self.resultado))
        self.redimension=self.v.after(120,redibujar)

    def mostrar(self,res):
        im=self.resultado.vista if res else self.entrada
        if im is None:return
        v=im.copy()
        v.thumbnail((max(50,self.lienzo.winfo_width()-16),max(50,self.lienzo.winfo_height()-16)),Image.Resampling.LANCZOS)
        self.ver_resultado=res
        if self.sel.current()==7 and not res and self.puntos:
            dibujo=ImageDraw.Draw(v)
            puntos=[((x+.5)*v.width/im.width,(y+.5)*v.height/im.height) for x,y in self.puntos]
            if len(puntos)>1:
                dibujo.line(puntos+([puntos[0]] if len(puntos)==4 else []),fill=VERDE,width=2)
            for x,y in puntos:dibujo.ellipse((x-4,y-4,x+4,y+4),fill=VERDE,outline='white')
        self.foto=ImageTk.PhotoImage(v)
        self.lienzo.config(image=self.foto,text='')

    def marcar(self,e):
        if self.sel.current()!=7 or not self.paths or self.ocupado or self.ver_resultado:return
        w,h=self.foto.width(),self.foto.height()
        u=(e.x-(self.lienzo.winfo_width()-w)/2+.5)/w
        v=(e.y-(self.lienzo.winfo_height()-h)/2+.5)/h
        if not (0<=u<1 and 0<=v<1):return
        if len(self.puntos)==4:self.puntos=[]
        self.puntos.append((max(0,min(self.entrada.width-1,u*self.entrada.width-.5)),
                            max(0,min(self.entrada.height-1,v*self.entrada.height-.5))))
        self.invalidar()
        self.estado.config(text=f'{len(self.puntos)} de 4 esquinas marcadas.')
        self.mostrar(False)

    def ejecutar(self):
        if self.ocupado or not self.paths:return
        self.ocupado=True
        self.resultado=None
        self.botones()
        self.estado.config(text='Procesando en este equipo…')
        modo=self.sel.current()
        if MODOS[modo][2] is fuente and self.ampliado.get():
            self.estado.config(text='Comparando con el catálogo local. La primera búsqueda puede tardar un minuto.')
        opts=dict(umbral=self.umbral.get(),textos=[t.get() for t in self.textos],puntos=list(self.puntos),
                  sistema=self.sistema.get(),ampliado=self.ampliado.get(),porcentajes=self.porcentajes.get())
        if modo==1:
            opts.update(metodo_tabla=self.opciones_tabla[self.metodo_tabla.get()],
                        solo_estructura=self.solo_estructura.get())
            if not self.solo_estructura.get():
                self.estado.config(text='Detectando celdas y leyendo su contenido. Las tablas largas pueden tardar varios minutos.')
        def trabajo():
            try:self.cola.put(procesar(modo,self.paths,opts))
            except Exception as e:self.cola.put(e)
        threading.Thread(target=trabajo,daemon=True).start()
        self.v.after(60,self.recibir)

    def recibir(self):
        try:r=self.cola.get_nowait()
        except queue.Empty:
            self.v.after(60,self.recibir)
            return
        self.ocupado=False
        if isinstance(r,Exception):
            self.estado.config(text='No se generó una copia. '+str(r))
            self.mostrar(False)
        else:
            self.resultado=r
            self.estado.config(text=r.mensaje)
            self.mostrar(True)
        self.botones()

    def guardar(self):
        r=self.resultado
        if not r or not r.ext:return
        path=filedialog.asksaveasfilename(initialfile=self.paths[0].stem+'-copia.'+r.ext,
                         defaultextension='.'+r.ext,filetypes=[(r.ext.upper(),'*.'+r.ext)],confirmoverwrite=False)
        if path:
            try:guardar(r,path)
            except FileExistsError:messagebox.showwarning('Elige otro nombre','Ese archivo ya existe. Se conserva intacto.')
            except OSError as e:messagebox.showerror('No se pudo guardar',str(e))
            except ValueError as e:messagebox.showerror('Revisar el nombre',str(e))
            else:self.estado.config(text='Copia guardada en '+path)

if __name__=='__main__':
    v=tk.Tk()
    t=Taller(v)
    v.mainloop()
