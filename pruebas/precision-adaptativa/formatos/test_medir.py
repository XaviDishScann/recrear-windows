"""Controles negativos y positivos del banco de formatos."""
from pathlib import Path
import runpy
import tempfile
import unittest

import numpy as np

m = runpy.run_path(str(Path(__file__).with_name("medir.py")))


class Control(unittest.TestCase):
    def setUp(self):
        self.base = np.full((150, 1050, 3), m["generar"]["PAPEL"], dtype=np.uint8)
        self.base[15:85, 401] = 0

    def comparar(self, imagen):
        return m["comparar_rgb"](imagen, self.base, 1)

    def test_exacta(self):
        r = self.comparar(self.base)
        self.assertEqual(r["exactos"], r["pixeles"])
        self.assertEqual(r["tinta"], 70)
        self.assertEqual(r["bordes_tp"], 142)
        self.assertEqual(r["bordes_fn"] + r["bordes_fp"], 0)

    def test_desplazamiento_de_un_pixel(self):
        r = self.comparar(np.roll(self.base, 1, axis=1))
        self.assertEqual(r["tinta_hasta_8"], 0)
        self.assertEqual(r["bordes_fn"], 72)
        self.assertEqual(r["bordes_fp"], 72)
        self.assertEqual(r["pixeles"] - r["exactos"], 140)

    def test_solo_un_canal(self):
        img = self.base.copy()
        img[20, 401, 0] = 9
        img[25, 401, 2] = 8
        r = self.comparar(img)
        self.assertEqual(r["tinta_hasta_8"], 69)
        self.assertEqual(r["exactos"], r["pixeles"] - 2)
        self.assertEqual(r["suma_absoluta"], 17)

    def test_dimensiones(self):
        with self.assertRaises(ValueError):
            self.comparar(self.base[:-1])
        with self.assertRaises(ValueError):
            m["cambios"](self.base, self.base[:, :-1])

    def test_tamano_rgba_y_alfa(self):
        a = np.zeros((1, 1, 4), np.uint8)
        b = a.copy()
        b[0, 0, 3] = 1
        self.assertEqual(m["cambios"](a, b), 1)
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "entrada.rgba"
            p.write_bytes(b"123")
            with self.assertRaises(ValueError):
                m["rgba"](p, 1, 1)

    def test_muestra_incompleta(self):
        with tempfile.TemporaryDirectory() as d:
            with self.assertRaises(ValueError):
                m["medir"](Path(d), Path(d))


if __name__ == "__main__":
    unittest.main()
