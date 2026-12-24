"""Partición de ilustraciones opacas de ocho bits, a escala nativa."""

import caras
import contactos_fin
import contornos
import cv2
import fotografia
import gradientes
import numpy as np
import paneles
import solapes


def predecir(im):
    if (
        not isinstance(im, np.ndarray)
        or im.dtype != np.uint8
        or im.ndim != 3
        or im.shape[2] != 3
        or not im.size
        or im.shape[0] * im.shape[1] > 100_000_000
    ):
        raise ValueError(
            "Se requiere una imagen opaca RGB de 8 bits, hasta 100 megapíxeles."
        )
    via = solapes.modelo(im)
    if via == "grafo":
        return fotografia.separar(im), via
    if via == "soportes":
        datos = paneles.paleta(paneles.corregida(im))
        m = caras.caras(im, datos=datos) if datos is not None else None
        if m is not None:
            m = caras.depurar(m)
            if m.min() != m.max():
                return contornos.separar(im, m, *datos[:3]), "caras"
    if via == "contactos":
        corregida = paneles.corregida(im)
        base = paneles.unir(paneles.relaciones(paneles.mapa(corregida)), 3)
        if base.min() != base.max():
            candidato = contactos_fin.mejorar(im, base, corregida=corregida)
            if candidato.min() != candidato.max():
                return candidato, via
            return base, via
    m, via = solapes.predecir(im)
    if via == "superficie":
        m = gradientes.mejorar(im, m)
    return m, via


def ejecutar(entrada, salida):
    if salida.exists() or salida.suffix.lower() != ".png":
        raise ValueError("Indica una ruta PNG nueva para las etiquetas.")
    im = cv2.imdecode(
        np.frombuffer(entrada.read_bytes(), np.uint8), cv2.IMREAD_UNCHANGED
    )
    m, via = predecir(im)
    ok, buf = cv2.imencode(".png", m, [cv2.IMWRITE_PNG_COMPRESSION, 2])
    if not ok or not np.array_equal(cv2.imdecode(buf, cv2.IMREAD_UNCHANGED), m):
        raise ValueError("La verificación del PNG de salida falló.")
    salida.parent.mkdir(exist_ok=True, parents=True)
    with salida.open("xb") as f:
        f.write(buf)
    print(f"{via} · {m.shape[1]} × {m.shape[0]} · {salida}")
