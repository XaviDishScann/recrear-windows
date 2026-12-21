"""Controles negativos sobre la contabilidad de zonas, sin compilar la app."""
from pathlib import Path
import runpy
import unittest

modulo = runpy.run_path(str(Path(__file__).with_name("verificar.py")))
verificar = modulo["verificar"]


def perfectas():
    return [(*k, n, n, n, 0, 0, 0 if k[2] in ("gris", "virado") else "-")
            for k, n in modulo["esperados"]()]


class Integridad(unittest.TestCase):
    def test_cobertura(self):
        self.assertEqual(len(verificar(perfectas())), 152)

    def test_faltantes_y_duplicados(self):
        filas = perfectas()
        for casos in (filas[1:], [*filas, filas[0]]):
            with self.assertRaises(ValueError):
                verificar(casos)

    def test_inconsistencia(self):
        for indice, valor in ((4, 0), (5, 100000), (6, 0), (7, 1), (8, 1), (9, 1)):
            filas = perfectas()
            caso = list(filas[-1])
            caso[indice] = valor
            filas[-1] = caso
            with self.assertRaises(ValueError):
                verificar(filas)


if __name__ == "__main__":
    unittest.main()
