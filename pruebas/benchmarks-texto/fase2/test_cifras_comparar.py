"""Pruebas sin datos externos del recuento de cifras."""
import json
from pathlib import Path
import runpy
import tempfile
import unittest

mod = runpy.run_path(str(Path(__file__).with_name("cifras_comparar.py")))


class Comparacion(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.d = Path(temp.name)
        self.ids = {"png", "jpg"}

    def archivo(self, nombre, filas):
        ruta = self.d / nombre
        ruta.write_text("".join(json.dumps(f) + "\n" for f in filas), encoding="utf-8")
        return ruta

    def test_rechaza_ejecuciones_parciales_o_invalidas(self):
        ok = {"id": "png", "af": []}
        for filas in ([ok], [ok, ok], [ok, {"id": "otra", "af": []}],
                      [ok, {"id": "jpg", "error": "fallo"}], [ok, {"id": "jpg", "af": None}]):
            with self.subTest(filas=filas), self.assertRaises(ValueError):
                mod["validar"](self.archivo("parcial", filas), self.ids)

    def test_el_objetivo_se_aplica_por_pista_sin_redondear(self):
        # Ambos porcentajes se mostrarían como 100,00 % con dos decimales.
        resultados = {p: {"lineas": 25_000, "aciertos": {"texto": {"despues": n}}}
                      for p, n in [("limpia", 25_000), ("digital", 24_999)]}
        self.assertEqual(mod["por_debajo"](resultados, 100), ["digital/texto"])
        self.assertEqual(mod["por_debajo"](resultados, 99), [])

    def test_las_omisiones_cuentan_y_las_mejoras_no_ocultan_perdidas(self):
        verdad = dict(texto="15-7", caja=[10, 10, 40, 20], fuente="Arimo", cuerpo=10, grosor=400, cursiva=False)
        pred = dict(text="15-7", x=10, y=18, w=30, size=10, ang=0, fam="Arimo", wt=400, it=False)
        muestra = self.d / "muestra.json"
        muestra.write_text(json.dumps([
            dict(image_id=i, documento="d", parte="train", pista=p,
                 lineas=[verdad, dict(verdad, caja=[10, 30, 40, 40])])
            for i, p in [("png", "limpia"), ("jpg", "digital")]
        ]), encoding="utf-8")
        a = self.archivo("a", [{"id": i, "af": [pred]} for i in self.ids])
        b = self.archivo("b", [{"id": "jpg", "af": []}, {"id": "png", "af": [dict(pred, y=38)]}])
        r = mod["comparar"](muestra, a, b, "train")
        self.assertEqual(r["limpia/train"]["aciertos"]["conjunta"],
                         dict(antes=1, despues=1, antes_pct=50, despues_pct=50, ganadas=1, perdidas=1))
        self.assertEqual(r["digital/train"]["aciertos"]["familia_exacta"]["despues"], 0)
        self.assertEqual(r["digital/train"]["lineas"], 2)
        self.assertEqual(r["digital/train"]["por_pagina"]["jpg"]["texto_exacto"], [1, 0])


if __name__ == "__main__":
    unittest.main()
