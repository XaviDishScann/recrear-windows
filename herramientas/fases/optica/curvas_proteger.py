"""Funciones de curvas_proteger. Adaptadas del piloto de superficies de Recrear."""

import cv2
import numpy as np
from scipy.ndimage import find_objects

from . import vegetacion as v
from .bloques import contar


def islas(im, antes, testigos, original):
    """Componentes 4-conexas y evidencia de continuidad sobre su silueta completa."""
    cc = v._componentes(antes)
    zonas = find_objects(cc)
    padre = np.zeros(len(zonas) + 1, np.int32)
    areas = contar(cc)
    for id, zona in enumerate(zonas, 1):
        padre[id] = original[zona][cc[zona] == id][0]
    ancla = {}
    for id in np.argsort(-areas, kind="stable"):
        ancla.setdefault(padre[id], int(id))
    w = cc.shape[1]
    perfiles = []
    for id, zona in enumerate(zonas, 1):
        dueno = int(padre[id])
        area = int(areas[id])
        if not dueno or id == ancla[dueno] or area < 3:
            continue
        y, x = np.nonzero(cc[zona] == id)
        y += zona[0].start
        x += zona[1].start
        if y.min() < 1 or x.min() < 1 or y.max() + 1 >= cc.shape[0] or x.max() + 1 >= w:
            continue
        pos = y * w + x
        vec = pos[:, None] + np.array([-1, 1, -w, w])
        propio, lado = np.nonzero(cc.ravel()[vec] != id)
        vecinos = vec[propio, lado]
        contacto = original.ravel()[vecinos]
        cortar = contacto == dueno
        largo = int(cortar.sum())
        if largo < 3:
            continue
        otro = int(((contacto != 0) & ~cortar).sum())
        fondo = int((contacto == 0).sum())
        per = len(vecinos)
        m = np.uint8(cc[zona] == id)
        curvas = cv2.findContours(m, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_NONE)[0]
        curva = max(curvas, key=len)
        envolvente = cv2.convexHull(curva)
        hull = cv2.contourArea(envolvente)
        largo_real = cv2.arcLength(curva, True)
        relleno = cv2.contourArea(curva) / max(1.0, hull)
        convexidad = cv2.arcLength(envolvente, True) / max(1.0, largo_real)
        rect = cv2.minAreaRect(curva)
        ejes = sorted(rect[1])
        ancho = ejes[0] + 1
        alto = ejes[1] + 1
        razon = ancho / alto
        # Fracción de tangentes continuas tras filtrar la escalera de la cuadrícula.
        c = curva.reshape(-1, 2).astype(float)
        paso = max(2, min(8, len(c) // 8))
        a = c - np.roll(c, paso, axis=0)
        b = np.roll(c, -paso, axis=0) - c
        cost = np.sum(a * b, axis=1) / np.maximum(
            1.0, np.linalg.norm(a, axis=1) * np.linalg.norm(b, axis=1)
        )
        continua = float(np.mean(cost > 0.80))
        contorno = pos[propio[cortar]]
        vecino = vecinos[cortar]
        pigmento = im.reshape(-1, 3)
        grad = np.abs(pigmento[contorno].astype(np.int16) - pigmento[vecino]).max(
            axis=1
        )
        apoyo = np.count_nonzero(testigos.ravel()[pos])
        rasgos = {
            "id": id,
            "dueno": dueno,
            "area": area,
            "per": per,
            "largo": largo,
            "otro": otro,
            "fondo": fondo,
            "exterior": (otro + fondo) / per,
            "testigos": apoyo / per,
            "fraccion": apoyo / area,
            "ancho": ancho,
            "alto": alto,
            "razon": razon,
            "relleno": relleno,
            "convexidad": convexidad,
            "continua": continua,
            "contraste": float(grad.mean()),
            "fuertes": float((grad >= 32).mean()),
            "tinta": int(antes[y[0], x[0]]),
            "toques": len(np.unique(contacto)),
        }
        perfiles.append((rasgos, pos))
    return perfiles


def reglas(r):
    curva = r["convexidad"] > 0.79 and r["relleno"] > 0.58
    exp = r["exterior"] > 0.06
    apoyo = r["testigos"] > 0.06
    suave = r["continua"] > 0.73
    fuerza = r["fuertes"] > 0.45
    # Segunda exploración en desarrollo. Los arcos largos y expuestos no necesitan
    # ser convexos si sus tangentes son continuas y la mayoría del borde contrasta.
    largo = suave and exp and fuerza and r["convexidad"] > 0.65 and r["relleno"] > 0.45
    isla = (
        r["convexidad"] > 0.90
        and r["relleno"] > 0.80
        and r["continua"] > 0.55
        and r["fuertes"] > 0.70
    )
    apoyada = curva and apoyo and (exp or r["continua"] > 0.5)
    natural = largo or apoyada or (exp and curva and fuerza and r["continua"] > 0.5)
    cerrada = isla and r["exterior"] == 0
    return {
        "natural": natural,
        "proteger": natural,
        "cerradas": natural or cerrada,
        "arcos": largo or apoyada,
        "fuerte": largo or apoyada or (exp and curva and fuerza),
        "suave": suave and exp and curva,
        "expuesta": exp and apoyo and curva,
        "expuesta_fuerte": exp and curva and fuerza,
        "arco": curva and suave and apoyo and fuerza,
        "triple": r["toques"] >= 3 and exp and curva,
        "lateral": r["otro"] > 4 and curva and apoyo,
        "fondo": r["fondo"] >= 3 and curva and apoyo,
    }


def restaurar(piloto, lista):
    indices = []
    valores = []
    inicio = int(piloto.max())
    if len(lista) + inicio > np.iinfo(piloto.dtype).max:
        return np.array([], np.int64), np.array([], piloto.dtype)
    for z, (r, pos) in enumerate(lista, 1):
        pos = pos[piloto.ravel()[pos] == r["dueno"]]
        if not len(pos):
            continue
        indices.append(pos)
        valores.append(np.full(len(pos), inicio + z, piloto.dtype))
    if not indices:
        return np.array([], np.int64), np.array([], piloto.dtype)
    return np.concatenate(indices), np.concatenate(valores)
