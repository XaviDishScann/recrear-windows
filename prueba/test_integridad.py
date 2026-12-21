"""Controles del evaluador. No son mediciones de calidad de Recrear.
Ejecutar con python -m unittest discover -s prueba -p test_integridad.py
"""
import contextlib
import io
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest
from unittest.mock import patch

if __package__:
    from . import fase3, windows
else:
    import fase3
    import windows


class Integridad(unittest.TestCase):
    def setUp(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.raiz = Path(d.name)
        self.ruta = self.raiz / "linea-base.json"
        self.base = json.loads((windows.AQUI / self.ruta.name).read_text(encoding="utf-8"))
        self.nombres = list(self.base["recrear"])

    def guardar(self):
        self.ruta.write_text(json.dumps(self.base), encoding="utf-8")

    def test_faltan_linea_base_imagen_o_medicion(self):
        with self.assertRaises(FileNotFoundError):
            windows.cargar_base(self.ruta, self.nombres, False)
        self.guardar()
        self.assertEqual(windows.cargar_base(self.ruta, self.nombres, False), self.base)
        with self.assertRaises(ValueError):
            windows.cargar_base(self.ruta, self.nombres[:-1], False)
        del self.base["precision_maxima"][windows.PM[0]]
        self.guardar()
        with self.assertRaises(ValueError):
            windows.cargar_base(self.ruta, self.nombres, False)

    def test_rechaza_mediciones_invalidas_y_regresiones(self):
        b = self.base["recrear"][self.nombres[0]]
        for cambio in (dict(nota=float("nan")), dict(nota=None), dict(nota=b["nota"] - 0.1), dict(piezas=-1),
                       dict(segundos=3*b["segundos"]+6), dict(svg_bytes=0), dict(svg_bytes=2*b["svg_bytes"])):
            with self.subTest(cambio=cambio), self.assertRaises(ValueError):
                windows.comparar("recrear", {**b, **cambio}, b)
        p = self.base["precision_maxima"][windows.PM[0]]
        with self.assertRaises(ValueError):
            windows.comparar("precision_maxima", {**p, "pixeles": p["pixeles"]+1}, p)

    def test_no_confunde_dos_ejecuciones_basicas_con_avx2(self):
        self.assertTrue(windows.comprobar_cpu("avx2", "x86-64", True))
        self.assertFalse(windows.comprobar_cpu("x86-64", "x86-64", False))
        for actual, segunda in [("x86-64", "x86-64"), ("avx2", "avx2"), (None, "x86-64")]:
            with self.assertRaises(ValueError):
                windows.comprobar_cpu(actual, segunda, True)

    def test_no_reutiliza_un_svg_viejo(self):
        salida = self.raiz / "viejo.svg"
        salida.write_bytes(b"<svg/>")
        with patch.object(subprocess, "run", return_value=subprocess.CompletedProcess([], 0, "{}", "")):
            with self.assertRaises(ValueError):
                windows.correr(self.raiz, "recrear", self.raiz / "a.png", salida)

    def test_un_fallo_no_reescribe_la_base_ni_reduce_el_denominador(self):
        self.guardar()
        anterior = self.ruta.read_bytes()
        (self.raiz / "imagenes").mkdir()
        for img in self.nombres:
            (self.raiz / "imagenes" / img).touch()
        sal = self.raiz / "salida"

        def medir(binarios, prog, orig, out, basica=False):
            if prog == "recrear":
                out.write_bytes(b"<svg/>")
                return dict(self.base["recrear"][orig.name], cpu="x86-64" if basica else "avx2")
            return dict(self.base["precision_maxima"][orig.name], nota_despues=100,
                        quedan=0, quedan_svg=0, parado=(orig.name == windows.PM[0]))

        with patch.object(windows, "AQUI", self.raiz), patch.object(windows, "correr", medir), \
                patch.object(windows, "paquete", return_value=True), contextlib.redirect_stdout(io.StringIO()):
            self.assertTrue(windows.main(self.raiz, sal, True, False))
        self.assertEqual(self.ruta.read_bytes(), anterior)
        resultado = json.loads((sal / "resultados.json").read_text(encoding="utf-8"))
        self.assertEqual(resultado["pruebas"], len(self.nombres) + len(windows.PM) + 1)
        self.assertEqual(resultado["fallos"], ["precision_maxima " + windows.PM[0]])
        self.assertEqual(resultado["avx2"]["iguales"], len(self.nombres))

    def test_faltan_formatos(self):
        self.guardar()
        for carpeta in ("imagenes", "fase3", "formatos"):
            shutil.copytree(windows.AQUI / carpeta, self.raiz / carpeta)
        fase3.muestras(self.raiz)
        (self.raiz / "formatos" / "castillo_q80.webp").unlink()
        with self.assertRaises(ValueError):
            fase3.muestras(self.raiz)
        shutil.rmtree(self.raiz / "formatos")
        with self.assertRaises(FileNotFoundError):
            fase3.muestras(self.raiz)

    def test_motor_y_comprobaciones_obligatorios(self):
        c = "foto.jpg 16 9 Fiel 80 60 0 0 0 51 356 -".split()
        self.assertFalse(fase3.verificar(c, "fiel"))
        self.assertTrue(fase3.verificar(c, "anterior"))
        for campo, valor in ((1, "0"), (3, "Ninguno"), (4, "nan"), (5, "145"), (6, "1"), (7, "-"), (8, "1")):
            con_error = c.copy()
            con_error[campo] = valor
            with self.subTest(campo=campo):
                self.assertTrue(fase3.verificar(con_error, "fiel"))
        c[3], c[7] = "Anterior", "-"
        self.assertFalse(fase3.verificar(c, "anterior"))
        c = "punto_1x1.png 1 1 Ninguno 100 0 0 - 0 0 120 -".split()
        self.assertFalse(fase3.verificar(c, "fiel"))
        c[1] = "2"
        self.assertTrue(fase3.verificar(c, "fiel"))

    def test_rechaza_una_decodificacion_a_menor_resolucion(self):
        tabla = self.raiz / "tabla.tsv"
        img = windows.AQUI / "imagenes" / "openmoji_castillo.png"
        for lado, correcto in [(618, True), (309, False)]:
            linea = f"{img.name}\t{lado}\t{lado}\tFiel\t80\t60\t0\t0\t0\t51\t356\t\n"
            tabla.write_text("\t".join(fase3.CABECERA) + "\n" + linea, encoding="utf-8")
            (_, motivo), = fase3.leer_tsv(tabla, [img], "fiel")
            self.assertEqual(not motivo, correcto)

    def test_filas_duplicadas_truncadas_o_ausentes(self):
        tabla = self.raiz / "tabla.tsv"
        linea = "a.jpg\t16\t9\tFiel\t80\t60\t0\t0\t0\t51\t356\t\n"
        rutas = [Path("a.jpg"), Path("b.jpg")]
        for filas in (linea, linea * 2, linea + "b.jpg\t3\t4\n"):
            tabla.write_text("\t".join(fase3.CABECERA) + "\n" + filas, encoding="utf-8")
            with self.assertRaises(ValueError):
                fase3.leer_tsv(tabla, rutas, "fiel")


if __name__ == "__main__":
    unittest.main()
