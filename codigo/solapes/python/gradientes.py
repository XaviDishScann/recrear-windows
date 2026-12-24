"""Separa pigmentos sobre soportes suaves. Solo necesita BGR y el mapa inicial.

Los contactos se miden sobre la cuadrícula nativa. Si un pigmento toca el
fondo con frecuencia, su presencia protege las piezas parcialmente tapadas
aunque su propio perímetro visible sea corto. Las decisiones de fusión son
locales a cada componente, no a toda la tinta. La rama de tintas aisladas
resuelve mezclas de dos pigmentos y el soporte en luz lineal.
"""

import cv2
import numpy as np
import vegetacion as v

_CRUZ = cv2.getStructuringElement(cv2.MORPH_CROSS, (3, 3))
_CUADRO = np.ones((3, 3), np.uint8)


def _paleta(im, m):
    clave = im[:, :, 0].astype(np.uint32)
    clave <<= 8
    clave += im[:, :, 1]
    clave <<= 8
    clave += im[:, :, 2]
    # Solo se muestrea para seleccionar tonos. Todos los píxeles se
    # clasifican a resolución completa, incluidas las islas pequeñas.
    area = np.count_nonzero(m)
    paso = max(1, area // 1_500_000)
    muestra = clave[m != 0][::paso]
    colores, frecuencias = np.unique(muestra, return_counts=True)
    orden = np.argsort(-frecuencias, kind="stable")[:254]
    tonos = colores[orden[frecuencias[orden] >= max(5.0, 0.000025 * area / paso)]]
    if len(tonos) < 2:
        return None, None
    tabla = np.zeros(1 << 24, np.uint8)
    tabla[tonos] = np.arange(1, len(tonos) + 1, dtype=np.uint8)
    return tabla[clave] * m, tonos


def _tono(clave):
    return v._LIN[np.array([(int(clave) >> j) & 255 for j in (16, 8, 0)])]


def _cubrir(im, mapa, m, borde, tintas):
    """Perfila la silueta estimando fracción de tinta y curvatura local."""
    exterior = cv2.dilate(m, _CUADRO) != 0
    y, x = np.nonzero((exterior & (m == 0)) | (borde != 0))
    h, w = m.shape
    valido = (y > 0) & (x > 0) & (y < h - 1) & (x < w - 1)
    y, x = y[valido], x[valido]
    fondo = v._LIN[np.uint8(np.median(im[:, [0, -1]], axis=1))]
    salida = mapa.copy()
    # En la franja incierta, ajustar la mezcla sobre ambos segmentos de
    # color. Rechazar observaciones poco contrastadas o ajenas al modelo.
    for inicio in range(0, len(y), 32000):
        i = y[inicio : inicio + 32000]
        j = x[inicio : inicio + 32000]
        base = fondo[i]
        observado = v._LIN[im[i, j]]
        d = tintas[None, :, :] - base[:, None, :]
        p = (observado - base)[:, None, :]
        a = np.clip(
            np.sum(p * d, axis=2) / np.maximum(1.0, np.sum(d * d, axis=2)), 0, 1
        )
        residuo = np.linalg.norm(p - a[:, :, None] * d, axis=2)
        indices = np.arange(len(i)), np.argmin(residuo, axis=1)
        alfa, distancia, d = a[indices], residuo[indices], d[indices]
        sel = (alfa > 0.15) & (distancia < 3.0) & (np.linalg.norm(d, axis=1) > 80.0)
        if not sel.any():
            continue
        i, j, base, d, alfa = i[sel], j[sel], base[sel], d[sel], alfa[sel]
        puntos = [(i + u, j + t) for u in (-1, 0, 1) for t in (-1, 0, 1)]
        muestras = np.array([v._LIN[im[indice]] for indice in puntos])
        etiquetas = np.array([mapa[indice] for indice in puntos])
        rho = np.sum((muestras - base) * d, axis=2) / np.sum(d * d, axis=1)
        error = np.linalg.norm((muestras - base) - rho[:, :, None] * d, axis=2)
        rho = np.where((error > 4.0) & (etiquetas != 0), 1.0, rho)
        # Una esquina convexa puede ocupar menos de media celda y pasar por
        # su centro. Estimar ese caso con la masa y los extremos axiales.
        masa = np.clip(rho, 0.0, 1.0).sum(axis=0)
        cresta = (np.maximum(rho[3], rho[5]) < alfa - 0.075) | (
            np.maximum(rho[1], rho[7]) < alfa - 0.075
        )
        esquina = (masa < 3.94) | (cresta & (masa < 4.25))
        agregar = (m[i, j] == 0) & ((alfa >= 0.5) | (esquina & (alfa > 0.40)))
        quitar = (m[i, j] != 0) & (alfa < 0.48) & ((masa > 4.08) | (alfa < 0.40))
        vecino = np.argmax(np.where(etiquetas > 0, rho, -1.0), axis=0)
        propietario = etiquetas[vecino, np.arange(len(i))]
        salida[i[agregar], j[agregar]] = propietario[agregar]
        salida[i[quitar], j[quitar]] = 0
    return salida


def _aislada(im, m, borde, ids, tonos):
    exp = np.bincount(ids[borde != 0], minlength=len(tonos) + 1)
    total = np.bincount(ids.ravel(), minlength=len(tonos) + 1)
    orden = np.argsort(-exp[1:], kind="stable") + 1
    longitud = exp.sum()
    area = np.count_nonzero(m)
    for t in orden:
        if exp[t] < 0.056 * longitud:
            break
        if total[t] < 4 * exp[t] or total[t] > 0.12 * area:
            continue
        s = next((k for k in orden if k != t and total[k] > 1.2 * exp[k]), 0)
        if not s or exp[s] < 0.045 * longitud:
            continue
        # Un tono muy expuesto y concentrado en una única isla. Descartar
        # pigmentos que se repiten en varias piezas o adornos dispersos.
        color = np.uint8(ids == t)
        _, componentes = cv2.connectedComponentsWithAlgorithm(
            color, 8, cv2.CV_32S, cv2.CCL_SAUF
        )
        if np.bincount(componentes.ravel())[1:].max() < 0.88 * total[t]:
            continue
        del componentes
        a, b = _tono(tonos[t - 1]), _tono(tonos[s - 1])
        d = b - a
        if d @ d < 25.0:
            continue
        contiguo = cv2.dilate(color, _CUADRO)
        y, x = np.nonzero((contiguo != 0) & (color == 0) & (m != 0))
        if len(y) > 250000:
            return None
        base = v._LIN[np.uint8(np.median(im[[0, -1]], axis=(0, 1)))]
        delta = v._LIN[im[y, x]] - a
        alfa = np.clip(np.sum(delta * d, axis=1) / (d @ d), 0.0, 1.0)
        residuo = np.linalg.norm(delta - alfa[:, None] * d, axis=1)
        # Cuando interviene el soporte, desmezclar en el plano de las tres
        # tintas. Un sistema casi singular no permite separar sus aportes.
        matriz = np.column_stack((d, base - a))
        if np.linalg.cond(matriz) > 150.0:
            continue
        beta = (delta @ np.linalg.pinv(matriz).T)[:, 0]
        incluir = (alfa < 0.5) | ((residuo > 3.0) & (beta < 0.5))
        color[y[incluir], x[incluir]] = 1
        mapa = _cubrir(im, m + color, m, borde, np.array([a, b]))
        return v._componentes(mapa)
    return None


def _fusion(z, testigos):
    """Contraer islas ornamentales en el grafo de componentes contiguas."""
    cc = v._componentes(z)
    n = int(cc.max()) + 1
    area = np.bincount(cc.ravel())
    claves = []
    for a in (cc, cc.T):
        x, y = a[:-1], a[1:]
        distintos = x != y
        if np.count_nonzero(distintos) > 2_000_000:
            return None
        claves.append(x[distintos].astype(np.int64) * n + y[distintos])
    pares, cantidad = np.unique(np.concatenate(claves), return_counts=True)
    grafo = [{} for _ in range(n)]
    for par, cuenta in zip(pares, cantidad):
        i, j = divmod(int(par), n)
        grafo[i][j] = grafo[j][i] = grafo[i].get(j, 0) + int(cuenta)
    apoyo = np.bincount(cc[testigos != 0], minlength=n)
    tabla = np.arange(n, dtype=np.uint16)
    minimo = max(25.0, 0.00003 * z.size)
    for i in np.argsort(area, kind="stable"):
        if i == 0:
            continue
        vecinos = grafo[i]
        exterior = vecinos.pop(0, 0)
        if not vecinos:
            continue
        mayor = max(vecinos, key=vecinos.get)
        if area[i] >= area[mayor]:
            continue
        interior = sum(vecinos.values())
        contacto = vecinos[mayor] / interior
        proporcion = exterior / (exterior + interior)
        confianza = apoyo[i] / (exterior + interior)
        encerrada = contacto > 0.95 and proporcion < 0.025
        debil = confianza < 0.08 and contacto >= 0.5 and proporcion < 0.40
        diminuta = area[i] <= minimo and contacto >= 0.66 and proporcion < 0.45
        if not (encerrada or debil or diminuta):
            continue
        tabla[i] = mayor
        receptor = grafo[mayor]
        receptor.pop(i)
        if exterior:
            receptor[0] = receptor.get(0, 0) + exterior
        for j, longitud in vecinos.items():
            if j != mayor:
                total = receptor.get(j, 0) + longitud
                receptor[j] = grafo[j][mayor] = total
                grafo[j].pop(i)
    for _ in range(n.bit_length()):
        tabla = tabla[tabla]
    return tabla[cc]


def mejorar(im, m):
    """Recibe BGR8 y etiquetas anteriores uint16, con 0 para el soporte."""
    mascara = np.uint8(m != 0)
    if min(m.shape) < 8 or m.size > 30_000_000 or not mascara.any():
        return m
    borde = mascara - cv2.erode(mascara, _CRUZ)
    longitud = np.count_nonzero(borde)
    if not 32 <= longitud <= 500000:
        return m
    ids, tonos = _paleta(im, mascara)
    if tonos is None:
        return m
    exterior = interior = 0
    for a, b in ((mascara, m), (mascara.T, m.T)):
        exterior += np.count_nonzero(a[:-1] != a[1:])
        interior += np.count_nonzero(b[:-1] != b[1:])
    interior -= exterior
    if interior < exterior / 16:
        if interior * 100 > exterior:
            return m
        propuesta = _aislada(im, mascara, borde, ids, tonos)
        return m if propuesta is None else propuesta
    # El perímetro interno es apreciable. Estimar el grafo a dos escalas
    # manteniendo todas las decisiones sobre el mapa de tamaño original.
    k = v._encajar(im, ids, mascara)
    contactos = v._contactos(ids, len(tonos) + 1, 2)
    contactos += v._contactos(ids, len(tonos) + 1, 4)
    # Tintas alejadas cromáticamente tienden a tocarse en la oclusión
    # aunque no compartan superficie. La atenuación es suave para conservar
    # las decoraciones de alto contraste rodeadas por una pieza mayor.
    claves = np.r_[0, tonos]
    bgr = np.column_stack([(claves >> j) & 255 for j in (16, 8, 0)]).astype(np.float64)
    salto = np.linalg.norm(bgr[:, None, :] - bgr[None, :, :], axis=2)
    contactos *= np.exp(-salto / 90.0)
    z = v._fusion(v._mcl(contactos, 1.55)[k], 0.083)
    exp = np.bincount(k[borde != 0], minlength=len(tonos) + 1)
    testigos = exp >= max(0.004 * longitud, 0.06 * exp.max())
    testigos[0] = False
    salida = _fusion(z, testigos[ids])
    return m if salida is None or salida.min() == salida.max() else salida
