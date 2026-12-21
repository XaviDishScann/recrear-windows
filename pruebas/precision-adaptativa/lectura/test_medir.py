"""Controles sin modelos ni fuentes para la comparación por celda."""
import json
from pathlib import Path
import runpy
import tempfile
import unittest

M = runpy.run_path(str(Path(__file__).with_name("medir.py")))
VERDAD = {"x": {"celdas": [{"texto": "07.35 %", "familia": "Ejemplo", "caja": [1, 1, 60, 22]}]}}
FILA = {"text": "07.35 %", "fam": "Ejemplo", "x": 4, "y": 16, "wt": 400, "size": 12, "ang": 0, "w": 40}


class Lectura(unittest.TestCase):
    def medir(self, *filas, repeticiones=1):
        with tempfile.TemporaryDirectory() as d:
            ruta = Path(d) / "predicciones.jsonl"
            ruta.write_text((json.dumps(dict(id="x", af=filas)) + "\n") * repeticiones, encoding="utf-8")
            return M["panel"](VERDAD, ruta)["total"]

    def test_coincidencia_literal_y_familia_independientes(self):
        self.assertEqual(self.medir(FILA)["texto_exacto"], 1)
        for texto in ["07.35%", "07,35 %", "07.35", "07.35 %]"]:
            r = self.medir(dict(FILA, text=texto))
            self.assertEqual((r["texto_exacto"], r["familia_exacta"]), (0, 1))
        self.assertEqual(self.medir(dict(FILA, fam="Sustituta"))["familia_exacta"], 0)

    def test_omision_duplicado_y_caja_ajena(self):
        for pred in [(), (FILA, FILA), (dict(FILA, caja=[70, 1, 90, 22]),)]:
            r = self.medir(*pred)
            self.assertEqual((r["celdas"], r["texto_exacto"], r["familia_exacta"]), (1, 0, 0))

    def test_rechaza_entradas_invalidas(self):
        for n in [0, 2]:
            with self.assertRaises(ValueError):
                self.medir(FILA, repeticiones=n)
        with self.assertRaises(ValueError):
            self.medir(dict(FILA, caja=[1, 1, 1, 10]))


if __name__ == "__main__":
    unittest.main()
