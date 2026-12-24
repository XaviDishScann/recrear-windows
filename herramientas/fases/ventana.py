"""Visor local de la sesión óptica. El hilo principal es el único que toca Tk."""

import os
import queue
import threading
import tkinter as tk
from datetime import datetime
from pathlib import Path
from tkinter import filedialog, messagebox, ttk

import cv2
import numpy as np
from PIL import Image, ImageTk
from registro import Registro, huella

FONDO = "#F1F4F8"
AZUL = "#1648B7"
MARINO = "#14243C"
GRIS = "#55677F"
VISTAS = ("Contornos", "Regiones", "Original")
FILTRO = [
    ("Imágenes", "*.png *.jpg *.jpeg *.bmp *.webp *.tif *.tiff"),
    ("Todos los archivos", "*.*"),
]


def _reabrir(sesion, original):
    from motor_optico import cargar_imagen

    im = cargar_imagen(original)
    reg = Registro.abrir(sesion, huella(im))
    if reg.actual.shape != im.shape[:2]:
        raise ValueError("Las dimensiones del mapa y de la imagen son diferentes.")
    return im, reg


def _mover(reg, cursor):
    if not 0 <= cursor <= len(reg.pasos):
        raise ValueError("Posición fuera del historial.")
    while reg.cursor > cursor:
        reg.deshacer()
    while reg.cursor < cursor:
        reg.rehacer()


def _nombre(paso):
    nombre = str(paso["etapa"]).replace("_", " ")
    if nombre.lower().startswith("f") and nombre[1:].isdigit():
        return "Fase " + nombre[1:]
    return nombre[:1].upper() + nombre[1:]


def _evidencia(datos):
    """No volcar árboles de miles de elementos en un control de texto."""
    if not isinstance(datos, dict):
        return str(datos)[:400]
    lineas = []
    for k, v in datos.items():
        titulo = str(k).replace("_", " ").capitalize()
        if isinstance(v, (list, dict)) and len(v) > 0:
            contenido = f"{len(v)} elementos"
        elif isinstance(v, bool):
            contenido = "Sí" if v else "No"
        elif isinstance(v, float):
            contenido = f"{v:.5g}".replace(".", ",")
        else:
            contenido = str(v)[:250]
        lineas.append(f"{titulo}  ·  {contenido}")
    return "\n".join(lineas)


def _vista(im, mapa, caja, tam, modo, corte):
    """Dibuja solo la parte visible. La línea divisoria opera en pantalla."""
    x0, y0, x1, y1 = caja
    w = tam[0]
    original = im[y0:y1, x0:x1]
    reducir = original.shape[1] > w
    original = cv2.resize(
        original,
        tam,
        interpolation=cv2.INTER_AREA if reducir else cv2.INTER_NEAREST_EXACT,
    )
    rgb = cv2.cvtColor(original, cv2.COLOR_BGR2RGB)
    if modo == VISTAS[2] or corte >= w:
        return Image.fromarray(rgb)
    region = mapa[y0:y1, x0:x1]
    if modo == VISTAS[1]:
        ids = cv2.resize(region, tam, interpolation=cv2.INTER_NEAREST_EXACT).astype(
            np.uint32
        )
        color = ids * np.uint32(2654435761)
        for canal in range(3):
            rgb[:, corte:, canal] = 55 + ((color[:, corte:] >> (8 * canal)) & 191)
        rgb[:, corte:][ids[:, corte:] == 0] = (228, 234, 242)
    else:
        # Un lado por par diferente en la cuadrícula nativa. Se incluye un
        # vecino fuera del recorte para que desplazar el visor no cree bordes.
        borde = np.zeros(region.shape, np.uint8)
        n = region.shape[0] - int(y1 == mapa.shape[0])
        borde[:n, :] = region[:n, :] != mapa[y0 + 1 : y0 + 1 + n, x0:x1]
        n = region.shape[1] - int(x1 == mapa.shape[1])
        borde[:, :n] |= region[:, :n] != mapa[y0:y1, x0 + 1 : x0 + 1 + n]
        borde = cv2.resize(
            borde * 255,
            tam,
            interpolation=cv2.INTER_AREA if reducir else cv2.INTER_NEAREST_EXACT,
        )
        rgb[:, corte:][borde[:, corte:] > 0] = (255, 45, 102)
    return Image.fromarray(rgb)


class Ventana:
    def __init__(self, raiz):
        self.raiz = raiz
        raiz.title("Recrear  ·  Estudio óptico")
        raiz.configure(bg=FONDO)
        raiz.geometry(
            f"{min(1260, raiz.winfo_screenwidth() - 70)}x{min(816, raiz.winfo_screenheight() - 96)}"
        )
        raiz.minsize(760, 520)
        raiz.protocol("WM_DELETE_WINDOW", self.cerrar)
        self.cola = queue.Queue()
        self.ocupada = False
        self.saliendo = False
        self.reg = self.im = self.alternativa = None
        self.original = self.sesion = None
        self.foto = self.arrastre = self.pendiente = None
        self.zoom = 1.0
        self.divisor = 0.5
        self.ox = self.oy = 0.0
        self.ajustada = True
        self.comparar = tk.BooleanVar(raiz, value=True)
        self.propuesta = tk.BooleanVar(raiz, value=False)
        self.estado = tk.StringVar(
            raiz, value="Abre una imagen para analizarla o retoma una sesión local."
        )
        self.lectura = tk.StringVar(raiz)
        self.escala = tk.StringVar(raiz, value="100 %")
        self.controles()
        for teclas, accion in [
            ("<Control-o>", self.nueva),
            ("<Control-s>", self.guardar),
            ("<Control-z>", lambda: self.paso(-1)),
            ("<Control-y>", lambda: self.paso(1)),
            ("<Control-0>", self.ajustar),
            ("<Control-1>", lambda: self.ampliar(1 / self.zoom)),
        ]:
            raiz.bind(teclas, lambda e, f=accion: f())
        raiz.after(55, self.recibir)

    def controles(self):
        estilo = ttk.Style(self.raiz)
        estilo.theme_use("clam")
        estilo.configure(
            ".", font=("Segoe UI", 10), background=FONDO, foreground=MARINO
        )
        estilo.configure(
            "TButton",
            padding=(10, 6),
            background="white",
            bordercolor="#D4DEEA",
            focuscolor="#90ACC8",
        )
        estilo.map(
            "TButton",
            background=[("active", "#E7EEFD")],
            foreground=[("disabled", "#8A9BB2")],
        )
        estilo.configure(
            "Primario.TButton", background=AZUL, foreground="white", bordercolor=AZUL
        )
        estilo.map(
            "Primario.TButton",
            background=[("active", "#0D3489"), ("disabled", "#405881")],
            foreground=[("disabled", "#D9E5FF")],
        )
        estilo.configure(
            "Treeview",
            rowheight=30,
            fieldbackground="white",
            background="white",
            borderwidth=0,
        )
        estilo.map(
            "Treeview",
            background=[("selected", "#DCE8FF")],
            foreground=[("selected", "#123B94")],
        )
        cabeza = tk.Frame(self.raiz, bg=MARINO, padx=15, pady=13)
        cabeza.pack(fill="x")
        tk.Label(
            cabeza, text="Recrear", font=("Segoe UI", 16, "bold"), bg=MARINO, fg="white"
        ).pack(side="left")
        tk.Label(
            cabeza,
            text="  /  Estudio óptico",
            font=("Segoe UI", 11),
            bg=MARINO,
            fg="#BBCCE6",
        ).pack(side="left")
        self.nuevo = ttk.Button(
            cabeza,
            text="Analizar imagen…",
            style="Primario.TButton",
            command=self.nueva,
        )
        self.abrir_sesion = ttk.Button(
            cabeza, text="Abrir sesión…", command=self.reabrir
        )
        self.copia = ttk.Button(cabeza, text="Guardar copia…", command=self.guardar)
        for b in (self.copia, self.abrir_sesion, self.nuevo):
            b.pack(side="right", padx=4)
        pie = ttk.Frame(self.raiz, padding=(14, 8))
        pie.pack(side="bottom", fill="x")
        self.barra = ttk.Progressbar(pie, mode="indeterminate", length=100)
        ttk.Label(pie, textvariable=self.lectura, foreground=GRIS).pack(
            side="right", padx=(7, 0)
        )
        ttk.Label(pie, textvariable=self.estado).pack(
            side="left", fill="x", expand=True
        )
        lateral = ttk.Frame(self.raiz, width=285, padding=(15, 12, 13, 0))
        lateral.pack(side="left", fill="y")
        lateral.pack_propagate(False)
        self.archivo = ttk.Label(
            lateral, text="Sin imagen", font=("Segoe UI", 11, "bold"), wraplength=252
        )
        self.archivo.pack(anchor="w")
        self.dim = ttk.Label(lateral, text="Procesamiento local", foreground=GRIS)
        self.dim.pack(anchor="w", pady=(2, 12))
        ttk.Label(lateral, text="Historial", font=("Segoe UI", 11, "bold")).pack(
            anchor="w"
        )
        botones = ttk.Frame(lateral)
        botones.pack(fill="x", pady=(7, 10))
        self.atras = ttk.Button(
            botones, text="←  Deshacer", command=lambda: self.paso(-1)
        )
        self.adelante = ttk.Button(
            botones, text="Rehacer  →", command=lambda: self.paso(1)
        )
        self.atras.pack(side="left", expand=True, fill="x")
        self.adelante.pack(side="left", expand=True, fill="x", padx=(6, 0))
        self.lista = ttk.Treeview(lateral, show="tree", height=6, selectmode="browse")
        self.lista.column("#0", width=238, minwidth=120, stretch=True)
        self.lista.pack(fill="both", expand=True)
        self.lista.bind("<<TreeviewSelect>>", self.elegir)
        self.titulo = ttk.Label(
            lateral, text="Evidencia", font=("Segoe UI", 11, "bold")
        )
        self.titulo.pack(anchor="w", pady=(10, 3))
        self.mostrar_alt = ttk.Checkbutton(
            lateral,
            text="Ver propuesta sin aplicar",
            variable=self.propuesta,
            command=self.ver_alternativa,
        )
        self.mostrar_alt.pack(anchor="w", pady=(0, 5))
        self.detalle = tk.Text(
            lateral,
            height=5,
            wrap="word",
            relief="flat",
            bg=FONDO,
            fg=GRIS,
            highlightthickness=0,
            font=("Segoe UI", 10),
            spacing3=3,
            state="disabled",
        )
        self.detalle.pack(fill="both", expand=True)
        self.carpeta = ttk.Button(
            lateral, text="Abrir carpeta de resultados", command=self.ver_carpeta
        )
        self.carpeta.pack(fill="x", pady=(6, 0))
        panel = ttk.Frame(self.raiz, padding=(0, 12, 13, 0))
        panel.pack(side="left", fill="both", expand=True)
        barra = ttk.Frame(panel)
        barra.pack(fill="x", pady=(0, 9))
        self.modo = ttk.Combobox(barra, state="readonly", values=VISTAS, width=11)
        self.modo.current(0)
        self.modo.pack(side="left")
        self.modo.bind("<<ComboboxSelected>>", self.dibujar)
        ttk.Checkbutton(
            barra, text="Comparar", variable=self.comparar, command=self.dibujar
        ).pack(side="left", padx=7)
        for txt, cmd in [("Ajustar", self.ajustar), ("+", lambda: self.ampliar(1.3))]:
            ttk.Button(
                barra, text=txt, width=6 if txt == "Ajustar" else 2, command=cmd
            ).pack(side="right", padx=2)
        ttk.Button(
            barra,
            textvariable=self.escala,
            width=7,
            command=lambda: self.ampliar(1 / self.zoom),
        ).pack(side="right")
        ttk.Button(
            barra, text="−", width=2, command=lambda: self.ampliar(1 / 1.3)
        ).pack(side="right", padx=2)
        self.lienzo = tk.Canvas(
            panel, bg="#1E2B3C", highlightthickness=0, cursor="arrow"
        )
        self.lienzo.pack(fill="both", expand=True)
        self.lienzo.bind("<Configure>", self.redimensionar)
        self.lienzo.bind(
            "<MouseWheel>",
            lambda e: self.ampliar(1.2 if e.delta > 0 else 1 / 1.2, e.x, e.y),
        )
        self.lienzo.bind("<ButtonPress-1>", self.iniciar)
        self.lienzo.bind("<B1-Motion>", self.mover)
        self.lienzo.bind("<Motion>", self.posicion)
        self.lienzo.bind("<Double-Button-1>", lambda e: self.ajustar())
        self.actualizar()

    def actualizar(self):
        reg = self.reg
        libre = not self.ocupada
        activo = libre and reg is not None
        for b, ok in [
            (self.nuevo, libre),
            (self.abrir_sesion, libre),
            (self.copia, activo and not self.propuesta.get()),
            (self.atras, activo and reg.cursor > 0),
            (self.adelante, activo and reg.cursor < len(reg.pasos)),
            (self.carpeta, activo),
            (
                self.mostrar_alt,
                activo
                and reg.cursor > 0
                and not reg.pasos[reg.cursor - 1][0]["aceptado"],
            ),
        ]:
            b.configure(state="normal" if ok else "disabled")
        self.lista.state(["!disabled" if libre else "disabled"])
        if not activo:
            return
        self.lista.selection_set(str(reg.cursor))
        self.lista.see(str(reg.cursor))
        texto = "Mapa inicial de regiones."
        if reg.cursor:
            d = reg.pasos[reg.cursor - 1][0]
            num = f"{d['cambios']:,}".replace(",", " ")
            accion = "Aplicada" if d["aceptado"] else "Descartada"
            texto = f"{accion} · {num} píxeles propuestos\n" + _evidencia(
                d["evidencia"]
            )
        self.detalle.configure(state="normal")
        self.detalle.delete("1.0", "end")
        self.detalle.insert("1.0", texto)
        self.detalle.configure(state="disabled")

    def lanzar(self, mensaje, tarea, fin):
        if self.ocupada:
            return
        self.ocupada = True
        self.actualizar()
        self.estado.set(mensaje)
        self.barra.pack(side="right", padx=8)
        self.barra.start(12)

        def ejecutar():
            try:
                resultado = tarea()
            except Exception as exc:  # noqa: BLE001 - el hilo comunica cada fallo a Tk.
                self.cola.put(("fallo", str(exc) or type(exc).__name__))
            else:
                self.cola.put(("hecho", (fin, resultado)))

        threading.Thread(target=ejecutar, name="Recrear óptico", daemon=True).start()

    def recibir(self):
        try:
            while True:
                tipo, dato = self.cola.get_nowait()
                if tipo == "avance":
                    self.estado.set(dato)
                    continue
                self.barra.stop()
                self.barra.pack_forget()
                self.ocupada = False
                if self.saliendo:
                    self.raiz.destroy()
                    return
                if tipo == "fallo":
                    self.propuesta.set(False)
                    self.alternativa = None
                    self.estado.set("No se completó la operación.")
                    messagebox.showerror("Estudio óptico", dato, parent=self.raiz)
                else:
                    fin, resultado = dato
                    fin(resultado)
                self.actualizar()
                self.dibujar()
        except queue.Empty:
            pass
        self.raiz.after(55, self.recibir)

    def instalar(self, datos, original, sesion):
        self.im, self.reg = datos
        self.original, self.sesion = original, sesion
        self.propuesta.set(False)
        self.alternativa = None
        self.archivo.configure(text=original.name[:70])
        h, w = self.im.shape[:2]
        self.dim.configure(text=f"{w} × {h} px  ·  {len(self.reg.pasos)} decisiones")
        self.lista.delete(*self.lista.get_children())
        self.lista.insert("", "end", iid="0", text="Punto de partida")
        for i, (d, *_) in enumerate(self.reg.pasos, 1):
            marca = "✓" if d["aceptado"] else "○"
            self.lista.insert("", "end", iid=str(i), text=f"{marca}   {_nombre(d)}")
        self.estado.set(
            "Rueda para ampliar  ·  Arrastra la imagen o la línea divisoria"
        )
        self.ajustar()

    def nueva(self):
        if self.ocupada:
            return
        ruta = filedialog.askopenfilename(
            parent=self.raiz, title="Elegir imagen original", filetypes=FILTRO
        )
        if not ruta:
            return
        padre = filedialog.askdirectory(
            parent=self.raiz, title="Carpeta para crear los resultados"
        )
        if not padre:
            return
        original = Path(ruta)
        raiz = Path(padre) / ("Recrear " + datetime.now().strftime("%Y-%m-%d %H-%M-%S"))

        def analizar():
            from motor_optico import procesar

            def progreso(numero, mensaje):
                self.cola.put(("avance", f"Fase {numero}  ·  {mensaje}"))

            return procesar(original, raiz, progreso=progreso)

        self.lanzar(
            "Preparando análisis…",
            analizar,
            lambda datos: self.instalar(datos, original, raiz / "sesion.npz"),
        )

    def reabrir(self):
        if self.ocupada:
            return
        ses = filedialog.askopenfilename(
            parent=self.raiz,
            title="Abrir sesión óptica",
            filetypes=[("Sesión de Recrear", "*.npz")],
        )
        if not ses:
            return
        ruta = filedialog.askopenfilename(
            parent=self.raiz,
            title="Elegir imagen original para verificar la sesión",
            filetypes=FILTRO,
        )
        if ruta:
            original, archivo = Path(ruta), Path(ses)
            self.lanzar(
                "Verificando original y sesión…",
                lambda: _reabrir(archivo, original),
                lambda datos: self.instalar(datos, original, archivo),
            )

    def guardar(self):
        if self.ocupada or self.reg is None or self.propuesta.get():
            return
        ruta = filedialog.asksaveasfilename(
            parent=self.raiz,
            title="Guardar nueva copia de la sesión",
            defaultextension=".npz",
            filetypes=[("Sesión de Recrear", "*.npz")],
            initialfile="sesion-copia.npz",
            confirmoverwrite=False,
        )
        if not ruta:
            return
        destino = Path(ruta)
        if destino.exists():
            messagebox.showwarning(
                "Archivo existente",
                "Elige un nombre nuevo para preservar el archivo.",
                parent=self.raiz,
            )
            return

        def guardar_copia():
            self.reg.guardar(destino)
            copia = Registro.abrir(destino, self.reg.imagen)
            if copia.cursor != self.reg.cursor or not np.array_equal(
                copia.actual, self.reg.actual
            ):
                raise ValueError("No se pudo verificar la copia.")

        self.lanzar(
            "Guardando sesión…",
            guardar_copia,
            lambda _: self.estado.set(f"Copia verificada  ·  {destino.name}"),
        )

    def ver_carpeta(self):
        if self.sesion:
            try:
                os.startfile(self.sesion.parent)
            except OSError as exc:
                messagebox.showerror(
                    "Carpeta de resultados", str(exc), parent=self.raiz
                )

    def elegir(self, _):
        sed = self.lista.selection()
        if self.reg is not None and not self.ocupada and sed:
            self.paso(int(sed[0]) - self.reg.cursor)

    def paso(self, direccion):
        if not direccion or self.ocupada or self.reg is None:
            return
        nuevo = self.reg.cursor + direccion
        if 0 <= nuevo <= len(self.reg.pasos):
            self.alternativa = None
            self.propuesta.set(False)
            self.lanzar(
                "Verificando el historial…",
                lambda: _mover(self.reg, nuevo),
                lambda _: self.estado.set(
                    f"Paso {nuevo} de {len(self.reg.pasos)}  ·  Original intacto"
                ),
            )

    def ver_alternativa(self):
        if self.propuesta.get():

            def listo(m):
                self.alternativa = m
                self.estado.set(
                    "Propuesta descartada en vista previa. La sesión sigue intacta."
                )

            self.lanzar(
                "Reconstruyendo propuesta…",
                lambda: self.reg.alternativa(self.reg.cursor - 1),
                listo,
            )
        else:
            self.alternativa = None
            self.estado.set("Mostrando la decisión registrada.")
            self.actualizar()
            self.dibujar()

    def ajustar(self):
        if self.im is None:
            return
        self.ajustada = True
        w, h = self.lienzo.winfo_width(), self.lienzo.winfo_height()
        alto, ancho = self.im.shape[:2]
        self.zoom = max(0.001, min((w - 30) / ancho, (h - 30) / alto))
        self.ox, self.oy = (w - ancho * self.zoom) / 2, (h - alto * self.zoom) / 2
        self.dibujar()

    def redimensionar(self, _):
        if self.ajustada and self.im is not None:
            self.ajustar()
        else:
            self.dibujar()

    def ampliar(self, factor, x=None, y=None):
        if self.im is None or self.ocupada:
            return
        self.ajustada = False
        if x is None:
            x, y = self.lienzo.winfo_width() / 2, self.lienzo.winfo_height() / 2
        nuevo = max(0.005, min(48.0, self.zoom * factor))
        self.ox = x - (x - self.ox) * nuevo / self.zoom
        self.oy = y - (y - self.oy) * nuevo / self.zoom
        self.zoom = nuevo
        self.dibujar()

    def dividido(self):
        return self.comparar.get() and self.modo.get() != VISTAS[2]

    def iniciar(self, e):
        if self.im is None or self.ocupada:
            return
        linea = (
            self.dividido() and abs(e.x - self.divisor * self.lienzo.winfo_width()) < 14
        )
        self.arrastre = (linea, e.x, e.y, self.ox, self.oy)

    def mover(self, e):
        if self.arrastre is None or self.ocupada:
            return
        linea, x, y, ox, oy = self.arrastre
        if linea:
            self.divisor = max(0.0, min(1.0, e.x / self.lienzo.winfo_width()))
        else:
            self.ajustada = False
            self.ox, self.oy = ox + e.x - x, oy + e.y - y
        self.dibujar()

    def posicion(self, e):
        if self.im is None or self.ocupada:
            return
        linea = (
            self.dividido() and abs(e.x - self.divisor * self.lienzo.winfo_width()) < 14
        )
        self.lienzo.configure(cursor="sb_h_double_arrow" if linea else "fleur")
        x, y = int((e.x - self.ox) // self.zoom), int((e.y - self.oy) // self.zoom)
        m = self.alternativa if self.alternativa is not None else self.reg.actual
        self.lectura.set(
            f"x {x}   y {y}   ·   Región {m[y, x]}"
            if 0 <= x < m.shape[1] and 0 <= y < m.shape[0]
            else ""
        )

    def dibujar(self, _=None):
        if self.pendiente is None:
            self.pendiente = self.raiz.after(16, self.pintar)

    def pintar(self):
        self.pendiente = None
        if self.ocupada:
            return
        c = self.lienzo
        w, h = c.winfo_width(), c.winfo_height()
        c.delete("all")
        if self.im is None:
            c.create_text(
                w / 2,
                h / 2 - 26,
                text="Inspecciona los límites por fase",
                fill="white",
                font=("Segoe UI", 16, "bold"),
            )
            c.create_text(
                w / 2,
                h / 2 + 12,
                text="Compara el original con los contornos y las regiones\nsin modificar la imagen de origen.",
                fill="#C0CDE1",
                justify="center",
                font=("Segoe UI", 11),
            )
            return
        alto, ancho = self.im.shape[:2]
        z = self.zoom
        self.escala.set(f"{z * 100:.1f} %".replace(".", ","))
        self.ox = max(min(30, w / 2) - ancho * z, min(self.ox, w - 30))
        self.oy = max(min(30, h / 2) - alto * z, min(self.oy, h - 30))
        x0, y0 = max(0, int(-self.ox / z)), max(0, int(-self.oy / z))
        x1, y1 = (
            min(ancho, int((w - self.ox) / z) + 1),
            min(alto, int((h - self.oy) / z) + 1),
        )
        dx, dy = round(self.ox + x0 * z), round(self.oy + y0 * z)
        tam = max(1, round((x1 - x0) * z)), max(1, round((y1 - y0) * z))
        medio = round(self.divisor * w)
        corte = max(0, medio - dx) if self.dividido() else 0
        mapa = self.alternativa if self.alternativa is not None else self.reg.actual
        imagen = _vista(self.im, mapa, (x0, y0, x1, y1), tam, self.modo.get(), corte)
        self.foto = ImageTk.PhotoImage(imagen, master=self.raiz)
        c.create_image(dx, dy, anchor="nw", image=self.foto)
        if self.dividido():
            c.create_line(medio, 0, medio, h, fill=MARINO, width=3)
            c.create_line(medio, 0, medio, h, fill="white")
            c.create_oval(
                medio - 13,
                h / 2 - 13,
                medio + 13,
                h / 2 + 13,
                fill="white",
                outline=MARINO,
            )
            c.create_text(
                medio, h / 2, text="↔", fill=MARINO, font=("Segoe UI", 13, "bold")
            )
            for x, txt in ((12, "Original"), (w - 120, self.modo.get())):
                c.create_rectangle(x, 12, x + 108, 39, fill=MARINO, outline="")
                c.create_text(
                    x + 54, 25, text=txt, fill="white", font=("Segoe UI", 10, "bold")
                )

    def cerrar(self):
        if self.ocupada:
            self.saliendo = True
            self.raiz.withdraw()
        else:
            self.raiz.destroy()


def abrir():
    raiz = tk.Tk()
    Ventana(raiz)
    raiz.mainloop()


if __name__ == "__main__":
    abrir()
