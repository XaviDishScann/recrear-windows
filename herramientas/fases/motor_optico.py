"""Motor óptico local. Entrada opaca, etiquetas sin dependencia del banco de prueba."""

import os
from pathlib import Path

for variable in ("OPENBLAS_NUM_THREADS", "OMP_NUM_THREADS", "MKL_NUM_THREADS"):
    os.environ[variable] = "1"

import cv2
import numpy as np
from flujo import fases
from registro import Registro, canon, huella


def cargar_imagen(ruta):
    imagen = cv2.imdecode(np.fromfile(ruta, dtype=np.uint8), cv2.IMREAD_UNCHANGED)
    if imagen is None or imagen.dtype != np.uint8:
        raise ValueError("Se necesita una imagen legible de 8 bits por canal.")
    if imagen.ndim == 2:
        imagen = cv2.cvtColor(imagen, cv2.COLOR_GRAY2BGR)
    if imagen.shape[2] == 4 and np.all(imagen[:, :, 3] == 255):
        imagen = cv2.cvtColor(imagen, cv2.COLOR_BGRA2BGR)
    if (
        imagen.shape[2] != 3
        or min(imagen.shape[:2]) < 8
        or imagen.shape[0] * imagen.shape[1] > 30_000_000
    ):
        raise ValueError(
            "Usa una imagen opaca de 8 × 8 píxeles como mínimo y hasta 30 megapíxeles."
        )
    return imagen


def etiquetas(ruta, m):
    bien, b = cv2.imencode(".png", m)
    if not bien or not np.array_equal(cv2.imdecode(b, -1), m):
        raise ValueError("Etiquetas PNG no verificadas")
    with Path(ruta).open("xb") as f:
        f.write(b.tobytes())


NOMBRES = [
    "Curvas iniciales",
    "Jerarquía multiescala",
    "Optimización global",
    "Estructura y textura",
    "Oclusión y profundidad",
    "Cobertura subpíxel",
    "Contornos vectoriales",
    "Verificación y guardado",
]


def inicial(im):
    from optica import curvas_motor as c
    from selector import local, modelo

    cv2.setNumThreads(1)
    via = modelo(im)
    if via != "superficie":
        base, metodo = local(im)
        return (
            (np.uint16(base != 0), None),
            base,
            dict(soporte=via, metodo="Solapes · " + metodo),
        )
    origen = c.preparar(im, c.v.segmentar(im))
    base = c.v._componentes(c.resolver_curvas(im, *origen), ordenar=True)
    return origen, base, dict(soporte=via, metodo="Curvas a resolución original")


def alternativas(reg, base, info):
    # Desacuerdo empírico entre agrupaciones. Las hipótesis comparten
    # observaciones: su divergencia no es una probabilidad calibrada.
    niveles = info["f2"]["niveles"]
    tablas = [*niveles]
    if "tabla" in info["f3"]:
        tablas.append(info["f3"]["tabla"])
    disputas = []
    for r in info["f2"]["contactos"]:
        a, b = r["a"], r["b"]
        votos = sum(t[a] == t[b] for t in tablas)
        if 0 < votos < len(tablas):
            fr = votos / len(tablas)
            disputas.append(
                dict(
                    par=[a, b],
                    fusion=votos,
                    total=len(tablas),
                    desacuerdo=4 * fr * (1 - fr),
                    largo=r["longitud"],
                )
            )
    info["f3"]["contactos_en_disputa"] = sorted(
        disputas, key=lambda x: -x["desacuerdo"] * x["largo"]
    )
    info["f3"]["criterio"] = "Discrepancia entre particiones, sin calibrar"
    if "tabla" in info["f3"]:
        c = np.asarray(info["f3"]["tabla"], np.uint16)[base]
        if (
            not np.array_equal(c, reg.actual)
            and info["f3"]["tabla"] != info["f3"]["aceptada"]
        ):
            reg.decidir(
                "3 · Propuesta sin veto",
                c,
                {"motivo": "contacto extenso o persistente"},
                False,
            )


def superficies(im, progreso=None, registrar=True):
    from profundidad import inferir

    if progreso:
        progreso(1, NOMBRES[0])
    origen, base, metodo = inicial(im)
    info = {}
    reg = (
        Registro(np.asarray(origen[0], dtype=np.uint16), huella(im))
        if registrar
        else None
    )
    flujo = fases(im, base, 5, info, origen)
    for i in range(1, 6):
        if i > 1 and progreso:
            progreso(i, NOMBRES[i - 1])
        f, m = next(flujo)
        if reg is None:
            continue
        if i == 1:
            info[f].update(metodo)
        if i == 3:
            alternativas(reg, base, info)
        if i == 4 and info[f].get("alternativa"):
            alt = reg.actual.copy()
            datos = info[f]["alternativa"]
            alt.ravel()[datos["pos"]] = datos["valor"]
            if not np.array_equal(alt, m):
                reg.decidir(
                    "4 · Perfil sin consenso",
                    alt,
                    {"motivo": "textura sin confirmar"},
                    False,
                )
        if i == 5:
            info[f]["profundidad"] = inferir(im, m)
        reg.decidir(f"{i} · {NOMBRES[i - 1]}", m, info[f])
    return m, reg, info


def cobertura(destino, im, m, reg):
    from matting import estimar

    datos = estimar(im, m)
    with (destino / "cobertura.npz").open("xb") as archivo:
        np.savez_compressed(archivo, **datos)
    reg.decidir(
        "6 · " + NOMBRES[5],
        m,
        {
            "muestras": len(datos["pos"]),
            "enlaces": int(datos["arcos"]),
            "con_perfil": int((datos["respaldo"] > 0).sum()),
            "referencia": "Cobertura local del lado propietario, no probabilidad",
            "desplazamiento": "Píxeles desde la cara exterior en la normal local",
            "sha_alfa": huella(datos["alfa"]),
        },
    )
    return datos


def procesar(ruta, directorio, progreso=None):
    """Publicar una carpeta completa solo al verificar la reapertura del historial."""
    import tempfile

    from vectorial import exportar

    destino = Path(directorio).absolute()
    if destino.exists():
        raise FileExistsError("Elige una carpeta de salida nueva")
    cv2.setNumThreads(1)
    im = cargar_imagen(ruta)
    m, reg, info = superficies(im, progreso)
    with tempfile.TemporaryDirectory(dir=destino.parent, prefix=".optico-") as tmp:
        d = Path(tmp)
        if progreso:
            progreso(6, NOMBRES[5])
        cobertura(d, im, m, reg)
        if progreso:
            progreso(7, NOMBRES[6])
        datos = exportar(d, im, m, info["f5"]["profundidad"]["orden"])
        reg.decidir("7 · " + NOMBRES[6], m, datos)
        if progreso:
            progreso(8, NOMBRES[7])
        etiquetas(d / "etiquetas.png", m)
        reg.decidir(
            "8 · " + NOMBRES[7],
            m,
            {
                "píxeles": m.size,
                "formato": "Etiquetas de 16 bits y deltas reversibles",
                "control": "Reapertura y comparación exacta con el mapa final",
            },
        )
        reg.guardar(d / "sesion.npz")
        vuelta = Registro.abrir(d / "sesion.npz", huella(im))
        if not np.array_equal(vuelta.actual, m) or vuelta.cursor != reg.cursor:
            raise ValueError("No se pudo verificar la copia de la sesión.")
        (d / "resumen.json").write_bytes(canon(reg.resumen()))
        d.rename(destino)
    return im, reg
