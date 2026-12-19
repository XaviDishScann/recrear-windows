# Fase 4: fuentes instaladas en el sistema (de pago o no)

La app lee también las fuentes instaladas (en Windows: %WINDIR%\Fonts y %LOCALAPPDATA%\Microsoft\Windows\Fonts):
nombre de la familia, grosor, estilo y permisos de la licencia (OS/2 fsType). No se copian ni se descargan: se usan
porque el usuario ya las tiene. Si su licencia no deja incrustarlas (o vienen en una colección .ttc), el SVG exportado
las nombra sin incrustarlas.

Prueba (en el Linux de desarrollo, con sus 26 familias instaladas): 36 líneas dibujadas con 22 familias instaladas
(genera_sistema), leídas por la app sin saber la fuente (prueba_fontatlas con RECREAR_SISTEMA=1, catálogo libre de 149
familias + las del sistema).

- Familia, grosor y estilo exactos: 31 de 36.
- 4 de los 5 fallos son fuentes con las mismas letras latinas entre sí (Unifont / Unifont Sample / Unifont-JP;
  WenQuanYi Zen Hei / Zen Hei Sharp): ninguna imagen puede distinguirlas.
- El otro fallo: FreeSans Oblique leída como Red Hat Display Light cursiva.
- Cuando una fuente libre dibuja igual que una instalada (Tinos y Liberation Serif), gana la instalada.

## En Windows real (GitHub Actions, windows-latest, 2026-12-19, run 50453723486, commit c7e7190)

82 familias instaladas leídas; 80 líneas dibujadas con ellas; catálogo libre vacío (solo las fuentes del sistema).

- Familia, grosor y estilo exactos: 59 de 80 (73,75 %).
- Idénticas píxel a píxel (la exacta o una «gemela»): 77 de 80 (96,25 %). Una gemela es otra fuente instalada que dibuja
  esa misma línea con los mismos píxeles: Cambria Math y Cambria, Cascadia Mono y Cascadia Code, MS UI Gothic y
  MS PGothic, las variantes de MingLiU, Nirmala UI y Nirmala Text, y las letras latinas de Ebrima, Gadugi,
  Microsoft Tai Le, PhagsPa, Myanmar Text… Ninguna imagen puede decir cuál se usó, y la recreación sale idéntica.
- No idénticas: 3. Gadugi Bold leída como Ebrima Bold, Leelawadee UI Bold como Segoe UI Bold y Microsoft YaHei UI
  Light como Segoe UI Light: comparten casi todas las letras latinas.

En Linux, con la misma medida: 36 de 36 idénticas píxel a píxel (32 exactas + 4 gemelas).
Resumen del registro de Windows: windows/resumen_windows.txt.
Archivos (Linux, catálogo libre vacío): muestra.json (la verdad, con gemelas y parecidas), resultado.json.
