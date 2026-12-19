# Referencias de Chrome 153 para la fase 6

Lo pide la tarea de la GPU (rama `gpu-fase5`). En `entradas/` hay 181 archivos: WebP, GIF, BMP, ICO, AVIF,
JPEG progresivo, PNG con paleta y animados (generados), los de `tests/gen_subida.py` de la web y 30 SVG y
30 PDF del corpus de `recrear-prueba` (train y holdout).

    cd /mnt/project-files/recrear-windows/gpu/fase6
    node referencias.js /ruta/a/la/app/web --chrome /ruta/al/chrome-153

Deja en `salida/` un `.json` por archivo y, si se abrió, un `.rgba` con los píxeles de `rlOrig()`.
Se puede cortar y volver a lanzar: salta lo hecho. No cambia nada fuera de esta carpeta.
