"""Partición determinista de ilustraciones opacas, sin acceso a las referencias."""

import cv2
import numpy as np
import paneles
import segmentar as s
import vegetacion


def modelo(im):
    """Selecciona hipótesis por soporte espacial de la superficie de fondo."""
    h, w = im.shape[:2]
    if min(h, w) < 8:
        return "grafo"
    salto = max(1, int(np.sqrt(h * w / 350000)))
    muestra = im[::salto, ::salto]
    # Cambios pequeños y localmente constantes son compatibles con planos de
    # color e ilustraciones. Ante textura intensa se usa el grafo de regiones.
    vec = cv2.absdiff(muestra[:, :-1], muestra[:, 1:])
    planos = (vec.max(axis=2) <= 2).mean()
    if planos < 0.18:
        return "grafo"
    bordes = np.vstack((im[0], im[-1], im[:, 0], im[:, -1])).astype(np.int16)
    base = np.rint(np.median(bordes, axis=0)).astype(np.int16)
    distancia = np.max(abs(bordes - base), axis=1)
    campo = np.max(abs(muestra.astype(np.int16) - base), axis=2)
    if (campo <= 25).mean() < 0.04:
        return "grafo"
    # Un soporte no constante pero suave exige ajustar la variación espacial.
    if (distancia <= 22).mean() > 0.92 and (distancia <= 1).mean() < 0.80:
        return "superficie"
    if (distancia <= 2).mean() < 0.50:
        return "grafo"
    # Identificar campos grandes y repetidos con presencia en el interior,
    # diferenciándolos de un dibujo aislado o una lámina multipanel.
    y, x = np.nonzero(campo > 16)
    if not len(x):
        return "grafo"
    muestra_tinta = muestra[y, x].astype(np.int32) >> 3
    cod = (muestra_tinta[:, 0] * 32 + muestra_tinta[:, 1]) * 32 + muestra_tinta[:, 2]
    hist = np.bincount(cod, minlength=32768)
    tipos = np.count_nonzero(hist >= campo.size * 0.002)
    if tipos <= 3:
        return "contactos"
    dominante = np.argmax(hist)
    c = cod == dominante
    celdas = (y[c] * 8 // campo.shape[0]) * 8 + x[c] * 8 // campo.shape[1]
    extension = np.unique(celdas).size
    if (distancia <= 2).mean() > 0.92 and (
        extension >= 24 or (campo <= 16).mean() < 0.4
    ):
        return "soportes"
    if (distancia <= 2).mean() > 0.92 and (campo <= 16).mean() > 0.5:
        return "silueta"
    return "contactos"


def predecir(im):
    if (
        not isinstance(im, np.ndarray)
        or im.dtype != np.uint8
        or im.ndim != 3
        or im.shape[2] != 3
        or not im.size
    ):
        raise ValueError("Se requiere una imagen BGR de 8 bits.")
    if im.shape[0] * im.shape[1] > 100_000_000:
        raise ValueError("La imagen supera los 100 megapíxeles.")
    via = modelo(im)
    if via == "contactos":
        m = paneles.segmentar(im)
    elif via == "superficie":
        m = vegetacion.segmentar(im)
    elif via == "soportes":
        m = s.motor("oclusiones", im)
    elif via == "silueta":
        m = s.motor("oclusiones", paneles.corregida(im))
    else:
        m = s.jerarquia(im, "regiones", 2048)
    if m.min() == m.max() and via != "grafo":
        m = s.jerarquia(im, "regiones", 2048)
        via = "grafo"
    if m.shape != im.shape[:2] or m.dtype != np.uint16:
        raise ValueError("Salida incompatible")
    return m, via
