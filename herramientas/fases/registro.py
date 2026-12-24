"""Registro de hipótesis y deltas de etiquetas. No usa referencias ni pickle."""

import hashlib
import json
import os
import tempfile
from pathlib import Path

import numpy as np


def huella(a):
    return hashlib.sha256(memoryview(np.ascontiguousarray(a)).cast("B")).hexdigest()


def canon(d):
    return json.dumps(
        d, sort_keys=True, ensure_ascii=False, allow_nan=False, separators=(",", ":")
    ).encode("utf8")


def validar(a, forma):
    if a.shape != forma or a.ndim != 2 or a.dtype != np.uint16:
        raise ValueError("Forma o tipo de mapa incorrectos")


class Registro:
    def __init__(self, origen, imagen):
        validar(origen, origen.shape)
        self.base = origen.copy(order="C")
        self.imagen = imagen
        self.actual = self.base.copy()
        self.pasos = []
        self.cursor = 0

    def decidir(self, etapa, candidato, evidencia, aceptar=True):
        """La propuesta puede rechazarse sin perder su alternativa."""
        validar(candidato, self.actual.shape)
        pos = np.flatnonzero(candidato.ravel() != self.actual.ravel()).astype(np.uint32)
        g = self.actual.ravel()[pos]
        h = candidato.ravel()[pos]
        antes = huella(self.actual)
        paso = {
            "etapa": etapa,
            "antes": antes,
            "despues": huella(candidato),
            "aceptado": bool(aceptar),
            "cambios": int(pos.size),
            "evidencia": json.loads(canon(evidencia)),
        }
        if self.cursor < len(self.pasos):
            del self.pasos[self.cursor :]
        self.pasos.append((paso, pos, g, h))
        if aceptar:
            self.actual.ravel()[pos] = h
        self.cursor += 1

    def _mover(self, avance):
        i = self.cursor if avance else self.cursor - 1
        if i < 0 or i >= len(self.pasos):
            raise IndexError("Fin del historial")
        d, pos, x, y = self.pasos[i]
        a, b = d["antes"], d["despues"]
        if not d["aceptado"]:
            b = a
            y = x
        if not avance:
            x, y, a, b = y, x, b, a
        m = self.actual.ravel()
        if huella(self.actual) != a or not np.array_equal(m[pos], x):
            raise ValueError("No coincide el punto de partida")
        if d["aceptado"]:
            m[pos] = y
        if huella(self.actual) != b:
            m[pos] = x
            raise ValueError("No coincide la reconstrucción")
        self.cursor += 1 if avance else -1
        return self.actual

    def deshacer(self):
        return self._mover(False)

    def rehacer(self):
        return self._mover(True)

    def alternativa(self, i):
        """Mapa candidato con el contexto de su decisión, sin modificar el cursor."""
        if not 0 <= i < len(self.pasos):
            raise IndexError(i)
        m = self.base.copy()
        for j, (d, pos, _, nuevo) in enumerate(self.pasos[: i + 1]):
            if d["aceptado"] or j == i:
                m.ravel()[pos] = nuevo
        if huella(m) != self.pasos[i][0]["despues"]:
            raise ValueError("Alternativa dañada")
        return m

    def resumen(self):
        return {
            "version": 1,
            "imagen": self.imagen,
            "forma": list(self.base.shape),
            "origen": huella(self.base),
            "actual": huella(self.actual),
            "cursor": self.cursor,
            "pasos": [d for d, *_ in self.pasos],
        }

    def guardar(self, ruta):
        ruta = Path(ruta)
        if ruta.exists():
            raise FileExistsError(ruta)
        datos = {"base": self.base}
        for i, (_, pos, g, h) in enumerate(self.pasos):
            datos.update({f"p{i}": pos, f"a{i}": g, f"b{i}": h})
        info = self.resumen()
        info["matrices"] = {k: huella(a) for k, a in datos.items()}
        bruto = canon(info)
        datos["json"] = np.frombuffer(bruto, np.uint8)
        datos["sello"] = np.frombuffer(hashlib.sha256(bruto).digest(), np.uint8)
        with tempfile.NamedTemporaryFile(dir=ruta.parent, delete=False) as f:
            tmp = Path(f.name)
        try:
            with tmp.open("wb") as f:
                np.savez_compressed(f, **datos)
            os.link(tmp, ruta)
        finally:
            tmp.unlink(missing_ok=True)

    @classmethod
    def abrir(cls, ruta, imagen=None):
        with np.load(ruta, allow_pickle=False) as z:
            bruto = z["json"].tobytes()
            if hashlib.sha256(bruto).digest() != z["sello"].tobytes():
                raise ValueError("Registro alterado")
            info = json.loads(bruto)
            if info["version"] != 1 or (
                imagen is not None and imagen != info["imagen"]
            ):
                raise ValueError("Versión o imagen incorrecta")

            def matriz(k):
                a = z[k]
                if huella(a) != info["matrices"][k]:
                    raise ValueError("Delta alterado")
                return a

            base = matriz("base")
            reg = cls(base, info["imagen"])
            if info["forma"] != list(base.shape) or huella(base) != info["origen"]:
                raise ValueError("Origen alterado")
            for i, d in enumerate(info["pasos"]):
                pos, g, h = (matriz(x + str(i)) for x in "pab")
                if (
                    pos.dtype != np.uint32
                    or g.dtype != np.uint16
                    or h.dtype != np.uint16
                    or pos.shape != g.shape
                    or g.shape != h.shape
                    or pos.ndim != 1
                    or len(pos) != d["cambios"]
                    or np.any(pos >= base.size)
                    or np.any(pos[1:] <= pos[:-1])
                ):
                    raise ValueError("Delta incompatible")
                reg.pasos.append((d, pos, g, h))
            if not 0 <= info["cursor"] <= len(reg.pasos):
                raise ValueError("Posición del historial incorrecta")
            for _ in range(info["cursor"]):
                reg.rehacer()
            if huella(reg.actual) != info["actual"]:
                raise ValueError("Estado final incorrecto")
            return reg
