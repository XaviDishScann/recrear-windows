"""Datos de Tesseract para el lector de libros y la lectura de PDF."""
from recursos import BASE, recibir

IDIOMAS = {
    'deu': (1525436, '19d219bbb6672c869d20a9636c6816a81eb9a71796cb93ebe0cb1530e2cdb22d'),
    'eng': (4113088, '7d4322bd2a7749724879683fc3912cb542f19906c83bcc1a52132556427170b2'),
    'fra': (1130365, 'ced037562e8c80c13122dece28dd477d399af80911a28791a66a63ac1e3445ca'),
    'lat': (3187463, '3859d8ba60404f4b79830622625bbc76fb4ee2808eac1ad360ffa77f0a533328'),
    'spa': (2294433, '6f2e04d02774a18f01bed44b1111f2cd7f3ba7ac9dc4373cd3f898a40ea6b464'),
}

def instalar():
    base = 'https://raw.githubusercontent.com/tesseract-ocr/tessdata_'
    for idioma, (n, sha) in IDIOMAS.items():
        nombre = idioma + '.traineddata'
        if not recibir(base + 'fast/main/' + nombre, BASE/'bhl/tessdata'/nombre, n, sha):
            raise OSError(nombre)
    if not recibir(base + 'best/main/eng.traineddata', BASE/'olm/modelos/tessdata/eng.traineddata',
                   15400601, '8280aed0782fe27257a68ea10fe7ef324ca0f8d85bd2fd145d1c2b560bcb66ba'):
        raise OSError('Falta el modelo de inglés para PDF.')

if __name__ == '__main__':
    instalar()
