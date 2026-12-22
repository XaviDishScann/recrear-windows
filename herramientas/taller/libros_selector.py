"""Lector local de palabras. No transmite imágenes."""
from pathlib import Path
import tkinter as tk
from tkinter import ttk,filedialog
import queue,threading
from PIL import Image,ImageTk,ImageOps

AZUL='#112b46'
VERDE='#086e64'
MODOS=('Escenas · contraste entre modelos','Escenas · PARSeq rápido','Español y tildes · ocho vistas')
AYUDA=('Para rótulos y palabras latinas sin tildes. Revisa desacuerdos entre modelos.',
       'Para letras latinas sin tildes, cifras y signos. Usa una sola red.',
       'Para acentos y caracteres como ñ. Conserva la propuesta de ocho vistas.')

def leer(im,modo):
    if modo==2:
        from libros_espanol import reconocer
        t,votos,tilde=reconocer(im)
        detalle=f'{votos[t]} de 8 vistas coinciden.' if votos[t] else 'Se verificó la puntuación por su posición.'
        extras=[z for z,_ in votos.most_common(4) if z and z!=t]
        if tilde!=t:detalle+=f' Comprueba también «{tilde}» por la forma del acento.'
        elif extras:detalle+=' Otras posibles lecturas incluyen '+', '.join(extras)[:105]+'.'
        return t,detalle
    if modo==1:
        import libros_parseq
        q=libros_parseq.reconocer(im)
        nota='Revisa los caracteres poco claros.' if q['minimo']<.9 else 'Compara la lectura con el recorte.'
        return q['texto'],nota
    import libros_contraste
    q=libros_contraste.reconocer(im)
    if q.get('otras') and q.get('coinciden') is False:
        nota='Hay discrepancias. Comprueba también '+', '.join('«'+x+'»' for x in q['otras'])[:120]+'.'
    elif q.get('coinciden'):
        nota='PARSeq y CLIP4STR coinciden. Comprueba los signos.'
    else:
        nota='Lectura con PARSeq. No se solicitó una segunda opinión automática.'
    return q['texto'],nota

class Palabras:
    def __init__(self,v):
        self.v=v
        v.title('Recrear  ·  Palabras impresas')
        v.geometry('710x605')
        v.minsize(615,550)
        v.configure(bg='white')
        self.resultado=tk.StringVar()
        self.cola=queue.Queue()
        self.im=None
        self.ocupado=False
        cab=tk.Frame(v,bg=AZUL,padx=24,pady=15)
        cab.pack(fill='x')
        tk.Label(cab,text='Palabras impresas',font=('Segoe UI Semibold',17),bg=AZUL,fg='white').pack(side='left')
        tk.Label(cab,text='Laboratorio local   ·   Sin conexión',font=('Segoe UI',10),bg=AZUL,fg='#aae4d7').pack(side='right')
        cuerpo=tk.Frame(v,bg='white',padx=24,pady=17)
        cuerpo.pack(fill='both',expand=True)
        self.modo=ttk.Combobox(cuerpo,state='readonly',values=MODOS,font=('Segoe UI',11))
        self.modo.current(0)
        self.modo.bind('<<ComboboxSelected>>',self.cambiar)
        self.modo.pack(fill='x',ipady=4)
        self.texto_ayuda=tk.Label(cuerpo,text=AYUDA[0],font=('Segoe UI',10),fg=VERDE,bg='white',
                                  justify='left',anchor='w',wraplength=550)
        self.texto_ayuda.pack(fill='x',pady=(6,10))
        self.abrir=ttk.Button(cuerpo,text='Elegir recorte de una palabra…',command=self.elegir)
        self.abrir.pack(fill='x',ipady=5)
        self.previa=tk.Label(cuerpo,text='Incluye todos los signos y deja un margen estrecho.',
                            font=('Segoe UI',11),fg='#3c5262',bg='#f2f6f9')
        self.previa.pack(fill='both',expand=True,pady=(12,5))
        self.detalle=tk.Label(cuerpo,bg='white',fg=AZUL,font=('Segoe UI',10),justify='left',anchor='w',
                              wraplength=550,height=3,text='Puedes cambiar de modo sin volver a abrir el archivo.')
        self.detalle.pack(fill='x',pady=3)
        self.campo=ttk.Entry(cuerpo,textvariable=self.resultado,state='readonly',font=('Segoe UI',17))
        self.campo.pack(fill='x',ipady=3)
        self.copiar=ttk.Button(cuerpo,text='Copiar lectura',command=self.copia,state='disabled')
        self.copiar.pack(fill='x',ipady=5,pady=(8,3))
        tk.Label(cuerpo,text='Resultado experimental. El archivo original queda intacto.',anchor='w',
                 font=('Segoe UI',10),fg='#4c6174',bg='white').pack(fill='x')
        v.bind('<Control-o>',lambda _:self.elegir())

    def elegir(self):
        if self.ocupado:return
        p=filedialog.askopenfilename(parent=self.v,title='Una palabra impresa',
            filetypes=[('Imágenes','*.png *.jpg *.jpeg *.bmp *.tif *.tiff *.webp')])
        if p:self.cargar(Path(p))

    def cargar(self,p):
        if self.ocupado:return
        self.resultado.set('')
        self.copiar.config(state='disabled')
        self.im=None
        try:
            with Image.open(p) as src:
                if src.width*src.height>5000000 or min(src.size)<3:
                    raise ValueError('Recorta una palabra de entre 3 píxeles por lado y cinco megapíxeles.')
                original=ImageOps.exif_transpose(src)
                if 'A' in original.getbands() or 'transparency' in original.info:
                    capa=original.convert('RGBA')
                    self.im=Image.new('RGB',capa.size,'white')
                    self.im.paste(capa,mask=capa.getchannel('A'))
                else:self.im=original.convert('RGB')
            escala=min(530/self.im.width,136/self.im.height,5.)
            tam=tuple(max(1,round(e*escala)) for e in self.im.size)
            self.foto=ImageTk.PhotoImage(self.im.resize(tam,Image.Resampling.LANCZOS))
            self.previa.config(image=self.foto,text='')
            self.cambiar()
        except Exception as ex:
            self.im=None
            self.previa.config(image='',text='Elige otro archivo.')
            self.detalle.config(text='No se pudo abrir la imagen. '+str(ex)[:115])

    def cambiar(self,event=None):
        if self.ocupado:return
        k=self.modo.current()
        self.texto_ayuda.config(text=AYUDA[k])
        if self.im is None:return
        self.resultado.set('')
        self.modo.config(state='disabled')
        self.copiar.config(state='disabled')
        self.abrir.config(state='disabled')
        self.detalle.config(text='Leyendo en este equipo…')
        self.ocupado=True
        im=self.im
        def trabajo():
            try:self.cola.put(leer(im,k))
            except Exception as ex:self.cola.put(('',str(ex)[:140]))
        threading.Thread(target=trabajo,daemon=True).start()
        self.v.after(30,self.recoger)

    def recoger(self):
        try:t,nota=self.cola.get_nowait()
        except queue.Empty:
            self.v.after(30,self.recoger)
            return
        self.ocupado=False
        self.abrir.config(state='normal')
        self.modo.config(state='readonly')
        self.resultado.set(t)
        self.detalle.config(text=nota if t else 'No se obtuvo una lectura. '+nota)
        self.copiar.config(state='normal' if t else 'disabled')

    def copia(self):
        if not self.resultado.get():return
        self.v.clipboard_clear()
        self.v.clipboard_append(self.resultado.get())
        self.copiar.config(text='Lectura copiada')
        self.v.after(1800,lambda:self.copiar.config(text='Copiar lectura'))

if __name__=='__main__':
    ventana=tk.Tk()
    Palabras(ventana)
    ventana.mainloop()
