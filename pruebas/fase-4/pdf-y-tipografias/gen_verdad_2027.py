import os
def pdf_con_texto(ruta):
    from reportlab.lib.pagesizes import A4
    from reportlab.pdfgen import canvas
    from reportlab.pdfbase import pdfmetrics
    from reportlab.pdfbase.ttfonts import TTFont
    c = canvas.Canvas(ruta, pagesize=A4)
    W, H = A4
    incrustada = None
    for f in ['/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf', '/usr/share/fonts/truetype/liberation/LiberationSerif-Regular.ttf']:
        if os.path.exists(f):
            pdfmetrics.registerFont(TTFont('Incrustada', f)); incrustada = 'Incrustada'; break
    c.setFillColorRGB(0.1, 0.2, 0.55); c.rect(0, H - 90, W, 90, fill=1, stroke=0)
    c.setFillColorRGB(1, 1, 1); c.setFont('Helvetica-Bold', 26); c.drawString(50, H - 58, 'Certificado de prueba')
    c.setFillColorRGB(0, 0, 0); c.setFont('Helvetica', 12)
    y = H - 140
    for t in ['Se certifica que el documento se abrió sin problemas.', 'Fecha: 15 de diciembre de 2027', 'Importe total: 1.234,56 €']:
        c.drawString(50, y, t); y -= 20
    if incrustada:
        c.setFont(incrustada, 14); c.drawString(50, y - 10, 'Texto con fuente incrustada: ñandú, acción, pingüino.'); y -= 40
    c.setFont('Times-Italic', 13); c.drawString(50, y - 10, 'Atentamente, la dirección')
    c.showPage(); c.save()

import os, sys
pdf_con_texto(sys.argv[1])
