"""Controles para que una edición de la evidencia no cambie denominadores ni el umbral."""
import json
from pathlib import Path
import runpy
import unittest

DIR = Path(__file__).resolve().parent
verificar = runpy.run_path(str(DIR/"verificar.py"))["verificar"]


class PruebaIntegridad(unittest.TestCase):
    def setUp(self):
        self.datos = json.loads((DIR/"cjk.json").read_text(encoding="utf8"))

    def test_recuentos(self):
        verificar(self.datos)

    def test_rango_imposible(self):
        self.datos["casos"][0]["rango_familia"] = 0
        with self.assertRaises(ValueError):
            verificar(self.datos)

    def test_borrar_un_fallo(self):
        self.datos["casos"].pop()
        with self.assertRaises(ValueError):
            verificar(self.datos)

    def test_umbral_distinto(self):
        self.datos["umbral_rel"] /= 2
        with self.assertRaises(ValueError):
            verificar(self.datos)

    def test_falso_positivo_oculto(self):
        self.datos["grupos"]["total"]["sin_fuente"]["falsos_positivos"] = 0
        with self.assertRaises(ValueError):
            verificar(self.datos)


if __name__ == "__main__":
    unittest.main()
