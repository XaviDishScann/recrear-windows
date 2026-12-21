"""Controles positivos y negativos de la medida, sin modelos de OCR."""
from pathlib import Path
import runpy
import unittest

import numpy as np

mod = runpy.run_path(str(Path(__file__).with_name("medir.py")))


class Prueba(unittest.TestCase):
    def setUp(self):
        self.antes = np.full((20, 40, 3), 210, np.uint8)
        self.antes[5:15, 5:9] = 15
        self.ideal = np.full_like(self.antes, 210)
        self.ideal[5:15, 11:15] = 15
        self.caja = [0, 0, 20, 20]
        self.cambio = dict(ok=True, caja=self.caja, antes="31.08", despues="64.57")

    def medir(self, imagen, **cambio):
        return mod["edicion"](self.antes, self.ideal, imagen, self.caja,
                             "31.08", "64.57", [{**self.cambio, **cambio}])

    def test_ideal(self):
        self.assertTrue(self.medir(self.ideal)["edicion_1a1"])

    def test_sin_cambio_aunque_se_declare_exito(self):
        self.assertFalse(self.medir(self.antes)["edicion_valida"])

    def test_solo_se_edito_la_celda_vecina(self):
        vecina = self.antes.copy()
        vecina[:, 20:] = self.ideal[:, :20]
        self.assertFalse(self.medir(vecina)["edicion_valida"])

    def test_cambio_bueno_con_dano_colateral(self):
        con_dano = self.ideal.copy()
        con_dano[4, 25] = 0
        self.assertFalse(self.medir(con_dano)["edicion_valida"])

    def test_diferencia_de_un_nivel_descarta_1a1(self):
        minimo = self.ideal.copy()
        minimo[0, 24, 0] += 1
        r = self.medir(minimo)
        self.assertTrue(r["edicion_valida"])
        self.assertFalse(r["edicion_1a1"])
        self.assertEqual((r["cambios_fuera_16"], r["cambios_fuera_1"]), (0, 1))

    def test_dimension_incorrecta(self):
        with self.assertRaises(ValueError):
            self.medir(self.ideal[:-1])

    def test_imagen_correcta_con_caja_incorrecta(self):
        self.assertFalse(self.medir(self.ideal, caja=[20, 0, 40, 20])["edicion_valida"])

    def test_separador_decimal_erroneo(self):
        self.assertFalse(self.medir(self.ideal, despues="64,57")["edicion_valida"])

    def test_doble_lectura_no_cuenta_dos_veces(self):
        c = dict(caja=self.caja, texto="31.08", familia="Arimo")
        l = dict(caja=self.caja, texto="31.08", fuente="Arimo")
        r = mod["lectura"]([c], [l, l])
        self.assertEqual((r["encontradas"], r["texto_exacto"]), (1, 0))


if __name__ == "__main__":
    unittest.main()
