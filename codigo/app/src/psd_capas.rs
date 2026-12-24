//! PSD v1 de 8 bits, con capas de píxeles RGB y una vista compuesta.
//! Las capas entran de abajo arriba. Las muestras RGBA usan alfa recto.
//! https://www.adobe.com/devnet-apps/photoshop/fileformatashtml/

pub struct CapaPsd<'a> {
    pub nombre: &'a str,
    pub x: i32,
    pub y: i32,
    pub w: usize,
    pub h: usize,
    pub rgba: &'a [u8],
    pub visible: bool,
    pub opacidad: u8,
}

const LADO_MAX: usize = 30_000;
const LIENZO_MAX: usize = 24_000_000;
const CAJAS_MAX: usize = 64_000_000;
const CAPAS_MAX: usize = 64;
const PSD_MAX: usize = i32::MAX as usize;
const EXCESO: &str = "El PSD superaría 2 GiB. Reduce la resolución o el número de capas.";
// Recurso privado de aplicación 4785. El nombre Pascal tiene siete bytes y
// el identificador de versión tiene dieciséis. La marca no autentica datos.
const RECURSO: &[u8] = b"8BIM\x12\xb1\x07Recrear\0\0\0\x10Recrear.Capas/01";

fn lado(val: usize) -> bool {
    (1..=LADO_MAX).contains(&val)
}

fn origen(val: i32) -> bool {
    // Admite capas fuera del lienzo y los recortes de capas desplazadas.
    (-(LADO_MAX as i32)..=2 * LADO_MAX as i32).contains(&val)
}

fn validar(w: usize, h: usize, rgba: &[u8]) -> Result<(), String> {
    if !lado(w) || !lado(h) {
        return Err(
            "Cada dimensión del PSD y sus capas debe medir entre 1 y 30 000 píxeles.".into(),
        );
    }
    if rgba.len() != 4 * w * h {
        return Err("Las dimensiones no coinciden con los datos RGBA.".into());
    }
    Ok(())
}

fn reservar(salida: &mut Vec<u8>, bytes: usize) -> Result<(), String> {
    if bytes > PSD_MAX.saturating_sub(salida.len()) {
        return Err(EXCESO.into());
    }
    salida
        .try_reserve(bytes)
        .map_err(|_| "Memoria insuficiente para el PSD.".to_string())
}

// El contador de cada bloque excluye sus cuatro bytes iniciales.
fn cerrar_bloque(salida: &mut [u8], inicio: usize) {
    let longitud = (salida.len() - inicio - 4) as u32;
    salida[inicio..inicio + 4].copy_from_slice(&longitud.to_be_bytes());
}

fn alinear(salida: &mut Vec<u8>, desde: usize, multiplo: usize) {
    let bytes = (salida.len() - desde).next_multiple_of(multiplo);
    salida.resize(desde + bytes, 0);
}

fn ascii_pascal(ch: char) -> u8 {
    if ch.is_ascii_graphic() || ch == ' ' {
        ch as u8
    } else {
        b'?'
    }
}

// Registros de las capas. La posición devuelta apunta a la primera longitud
// de canal. Las cuatro longitudes se completan al comprimir los planos.
fn registro(salida: &mut Vec<u8>, capa: &CapaPsd<'_>, id: u32) -> Result<usize, String> {
    let abajo = capa
        .y
        .checked_add(capa.h as i32)
        .ok_or("Coordenada vertical fuera de rango.")?;
    let derecha = capa
        .x
        .checked_add(capa.w as i32)
        .ok_or("Coordenada horizontal fuera de rango.")?;
    let sugerido = format!("Recrear · Capa {id}");
    let nombre = if capa.nombre.trim().is_empty() {
        &sugerido
    } else {
        capa.nombre
    };
    let unidades = nombre.encode_utf16().count();
    if unidades > 255 || nombre.contains('\0') {
        return Err(
            "Usa un nombre de capa de hasta 255 unidades UTF-16 y sin caracteres nulos.".into(),
        );
    }
    // Registro y etiquetas fijas, nombre Pascal, UTF-16 y alineación.
    reservar(salida, 128 + 3 * unidades)?;
    for v in [capa.y, capa.x, abajo, derecha] {
        salida.extend_from_slice(&v.to_be_bytes());
    }
    salida.extend_from_slice(&4u16.to_be_bytes());
    let longitudes = salida.len() + 2;
    for canal in [-1i16, 0, 1, 2] {
        salida.extend_from_slice(&canal.to_be_bytes());
        salida.extend_from_slice(&[0; 4]);
    }
    salida.extend_from_slice(b"8BIMnorm");
    // El bit 1 indica que la capa está oculta. El bit 3 activa el indicador
    // de contenido significativo, con el bit 4 a cero para capas de píxeles.
    let flags = if capa.visible { 8 } else { 10 };
    salida.extend_from_slice(&[capa.opacidad, 0, flags, 0]);
    let extra = salida.len();
    salida.extend_from_slice(&[0; 12]); // longitud, máscara adicional y rangos

    let pascal = salida.len();
    salida.push(nombre.chars().count() as u8);
    salida.extend(nombre.chars().map(ascii_pascal));
    alinear(salida, pascal, 4);

    // El bloque Unicode conserva el nombre completo, incluidos los acentos.
    salida.extend_from_slice(b"8BIMluni");
    let unicode = salida.len();
    salida.extend_from_slice(&[0; 4]);
    salida.extend_from_slice(&(unidades as u32).to_be_bytes());
    for unidad in nombre.encode_utf16() {
        salida.extend_from_slice(&unidad.to_be_bytes());
    }
    alinear(salida, unicode, 4);
    cerrar_bloque(salida, unicode);
    salida.extend_from_slice(b"8BIMlyid");
    salida.extend_from_slice(&4u32.to_be_bytes());
    salida.extend_from_slice(&id.to_be_bytes());
    cerrar_bloque(salida, extra);
    Ok(longitudes)
}

// PackBits por fila. Los literales y las repeticiones codifican como máximo
// 128 muestras. El byte reservado 0x80 no se emite.
fn packbits(fila: &[u8], salida: &mut Vec<u8>) {
    let mut i = 0;
    while i < fila.len() {
        let inicio = i;
        let limite = (i + 128).min(fila.len());
        while i < limite && fila[i] == fila[inicio] {
            i += 1;
        }
        if i - inicio >= 3 {
            salida.push((257 - (i - inicio)) as u8);
            salida.push(fila[inicio]);
        } else {
            while i < limite {
                if i + 2 < fila.len() && fila[i] == fila[i + 1] && fila[i] == fila[i + 2] {
                    break;
                }
                i += 1;
            }
            salida.push((i - inicio - 1) as u8);
            salida.extend_from_slice(&fila[inicio..i]);
        }
    }
}

fn canal_capa(
    salida: &mut Vec<u8>,
    capa: &CapaPsd<'_>,
    canal: usize,
    fila: &mut Vec<u8>,
) -> Result<(), String> {
    reservar(salida, 2 + 2 * capa.h)?;
    salida.extend_from_slice(&1u16.to_be_bytes()); // RLE
    let tabla = salida.len();
    salida.resize(tabla + 2 * capa.h, 0);
    for (y, rgba) in capa.rgba.chunks_exact(4 * capa.w).enumerate() {
        fila.clear();
        // Los píxeles fuera de la máscara no arrastran información de otras capas.
        fila.extend(
            rgba.chunks_exact(4)
                .map(|p| if p[3] == 0 { 0 } else { p[canal] }),
        );
        // Cada paquete consume al menos una muestra y añade a lo sumo un byte.
        reservar(salida, 2 * capa.w)?;
        let antes = salida.len();
        packbits(fila, salida);
        let tam = (salida.len() - antes) as u16;
        let pos = tabla + 2 * y;
        salida[pos..pos + 2].copy_from_slice(&tam.to_be_bytes());
    }
    Ok(())
}

/// Exporta capas independientes con su desplazamiento, opacidad y visibilidad.
/// El compuesto debe corresponder al estado actual del lienzo.
pub fn codificar(
    w: usize,
    h: usize,
    capas: &[CapaPsd<'_>],
    compuesto: &[u8],
) -> Result<Vec<u8>, String> {
    validar(w, h, compuesto)?;
    if !(1..=CAPAS_MAX).contains(&capas.len()) || w * h > LIENZO_MAX {
        return Err("El PSD admite de 1 a 64 capas y un lienzo de hasta 24 megapíxeles.".into());
    }
    let mut area = 0;
    for c in capas {
        validar(c.w, c.h, c.rgba)?;
        area += c.w * c.h;
        if !origen(c.x) || !origen(c.y) || area > CAJAS_MAX {
            return Err("La posición o el área total de las capas excede los límites.".into());
        }
    }
    let alfa = compuesto.chunks_exact(4).any(|p| p[3] != 255);
    let canales = if alfa { 4usize } else { 3 };
    let bytes_vista = 2 + canales * w * h;
    if bytes_vista > PSD_MAX {
        return Err(EXCESO.into());
    }

    let mut salida = Vec::new();
    salida.extend_from_slice(b"8BPS");
    salida.extend_from_slice(&1u16.to_be_bytes());
    salida.extend_from_slice(&[0; 6]);
    salida.extend_from_slice(&(canales as u16).to_be_bytes());
    salida.extend_from_slice(&(h as u32).to_be_bytes());
    salida.extend_from_slice(&(w as u32).to_be_bytes());
    salida.extend_from_slice(&8u16.to_be_bytes());
    salida.extend_from_slice(&3u16.to_be_bytes()); // RGB
    salida.extend_from_slice(&[0; 4]); // sin paleta
    salida.extend_from_slice(&(RECURSO.len() as u32).to_be_bytes());
    salida.extend_from_slice(RECURSO);

    let seccion = salida.len();
    let info = seccion + 4;
    salida.extend_from_slice(&[0; 8]);
    // Un contador negativo designa el cuarto plano como transparencia del compuesto.
    let cantidad = capas.len() as i16;
    salida.extend_from_slice(&(if alfa { -cantidad } else { cantidad }).to_be_bytes());
    let mut longitudes = Vec::with_capacity(capas.len());
    for (i, capa) in capas.iter().enumerate() {
        longitudes.push(registro(&mut salida, capa, i as u32 + 1)?);
    }
    let mut fila = Vec::with_capacity(LADO_MAX);
    for (capa, mut pos) in capas.iter().zip(longitudes) {
        for canal in [3, 0, 1, 2] {
            let inicio = salida.len();
            canal_capa(&mut salida, capa, canal, &mut fila)?;
            let bytes = (salida.len() - inicio) as u32;
            salida[pos..pos + 4].copy_from_slice(&bytes.to_be_bytes());
            pos += 6;
        }
    }
    reservar(&mut salida, 7)?;
    alinear(&mut salida, info, 4);
    cerrar_bloque(&mut salida, info);
    salida.extend_from_slice(&[0; 4]); // sin máscara global
    cerrar_bloque(&mut salida, seccion);

    // Vista de compatibilidad en planos RGB[A] sin comprimir. Photoshop
    // almacena el color semitransparente de la vista sobre blanco. Los
    // planos propios de cada capa conservan sus muestras sin esa mezcla.
    reservar(&mut salida, bytes_vista)?;
    salida.extend_from_slice(&0u16.to_be_bytes());
    for canal in 0..canales {
        salida.extend(compuesto.chunks_exact(4).map(|p| match (canal, p[3]) {
            (3, a) => a,
            (_, 0) => 0,
            (_, 255) => p[canal],
            (_, a) => 255 - (((255 - p[canal] as u16) * a as u16 + 127) / 255) as u8,
        }));
    }
    Ok(salida)
}

pub struct Leida {
    pub nombre: String,
    pub x: i32,
    pub y: i32,
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
    pub visible: bool,
    pub opacidad: u8,
}

type Lectura<T> = Result<T, &'static str>;
const INVALIDO: &str = "El PSD de Recrear está dañado o se guardó con un formato diferente.";
const RLE_INVALIDO: &str = "Los datos comprimidos de una capa PSD están dañados.";

// Cada bloque queda confinado a sus propios bytes, aunque su cabecera
// indique longitudes erróneas. No se reserva memoria según el tamaño declarado.
struct Cursor<'a>(&'a [u8]);

impl<'a> Cursor<'a> {
    fn tomar(&mut self, n: usize) -> Lectura<&'a [u8]> {
        let (datos, resto) = self.0.split_at_checked(n).ok_or(INVALIDO)?;
        self.0 = resto;
        Ok(datos)
    }
    fn exigir(&mut self, esperado: &[u8]) -> Lectura<()> {
        if self.tomar(esperado.len())? != esperado {
            return Err(INVALIDO);
        }
        Ok(())
    }
    fn fin(self) -> Lectura<()> {
        if self.0.is_empty() {
            Ok(())
        } else {
            Err(INVALIDO)
        }
    }
    fn corto(&mut self) -> Lectura<i16> {
        Ok(i16::from_be_bytes(
            self.tomar(2)?.try_into().map_err(|_| INVALIDO)?,
        ))
    }
    fn entero(&mut self) -> Lectura<i32> {
        Ok(i32::from_be_bytes(
            self.tomar(4)?.try_into().map_err(|_| INVALIDO)?,
        ))
    }
    fn longitud(&mut self) -> Lectura<usize> {
        usize::try_from(self.entero()?).map_err(|_| INVALIDO)
    }
    fn bloque(&mut self) -> Lectura<Cursor<'a>> {
        let n = self.longitud()?;
        Ok(Cursor(self.tomar(n)?))
    }
}

fn leer_nombre(mut extra: Cursor<'_>, id: usize) -> Lectura<String> {
    extra.exigir(&[0; 8])?;
    let len = extra.tomar(1)?[0] as usize;
    let pascal = extra.tomar(len)?;
    extra.exigir(&[0; 3][..3 - len % 4])?;
    extra.exigir(b"8BIMluni")?;
    let mut uni = extra.bloque()?;
    let n = uni.longitud()?;
    if !(1..=255).contains(&n) {
        return Err(INVALIDO);
    }
    let pares = uni
        .tomar(n * 2)?
        .chunks_exact(2)
        .map(|b| u16::from_be_bytes([b[0], b[1]]));
    let nombre = char::decode_utf16(pares)
        .collect::<Result<String, _>>()
        .map_err(|_| INVALIDO)?;
    if nombre.trim().is_empty()
        || nombre.contains('\0')
        || !nombre.chars().map(ascii_pascal).eq(pascal.iter().copied())
    {
        return Err(INVALIDO);
    }
    if n % 2 != 0 {
        uni.exigir(&[0; 2])?;
    }
    uni.fin()?;
    extra.exigir(b"8BIMlyid\0\0\0\x04")?;
    extra.exigir(&(id as u32).to_be_bytes())?;
    extra.fin()?;
    Ok(nombre)
}

fn leer_registro(info: &mut Cursor<'_>, id: usize) -> Lectura<(Leida, [usize; 4])> {
    let y = info.entero()?;
    let x = info.entero()?;
    let h = info.entero()?.checked_sub(y).ok_or(INVALIDO)? as usize;
    let w = info.entero()?.checked_sub(x).ok_or(INVALIDO)? as usize;
    if !lado(w) || !lado(h) || !origen(x) || !origen(y) || info.corto()? != 4 {
        return Err(INVALIDO);
    }
    let mut largos = [0; 4];
    for (canal, largo) in [-1, 0, 1, 2].into_iter().zip(&mut largos) {
        if info.corto()? != canal {
            return Err(INVALIDO);
        }
        *largo = info.longitud()?;
    }
    info.exigir(b"8BIMnorm")?;
    let opacidad = info.tomar(1)?[0];
    info.exigir(&[0])?;
    let visible = match info.tomar(1)?[0] {
        8 => true,
        10 => false,
        _ => return Err(INVALIDO),
    };
    info.exigir(&[0])?;
    let nombre = leer_nombre(info.bloque()?, id)?;
    Ok((
        Leida {
            nombre,
            x,
            y,
            w,
            h,
            rgba: Vec::new(),
            visible,
            opacidad,
        },
        largos,
    ))
}

fn desempaquetar(datos: &[u8], rgba: &mut [u8], canal: usize) -> Lectura<()> {
    let mut restan = rgba;
    let mut r = Cursor(datos);
    while !r.0.is_empty() {
        let control = r.tomar(1)?[0] as usize;
        let n = match control {
            0..=127 => control + 1,
            128 => return Err(RLE_INVALIDO),
            _ => 257 - control,
        };
        let (destino, resto) = restan.split_at_mut_checked(4 * n).ok_or(RLE_INVALIDO)?;
        restan = resto;
        if control < 128 {
            for (p, &v) in destino.chunks_exact_mut(4).zip(r.tomar(n)?) {
                p[canal] = v;
            }
        } else {
            let v = r.tomar(1)?[0];
            for p in destino.chunks_exact_mut(4) {
                p[canal] = v;
            }
        }
    }
    if !restan.is_empty() {
        return Err(RLE_INVALIDO);
    }
    Ok(())
}

// Verifica la tabla de filas antes de materializar la capa. La compresión
// propia produce entre 2 y 256 bytes por cada 128 muestras de una fila.
fn filas<'a>(datos: &'a [u8], w: usize, h: usize) -> Lectura<(&'a [u8], &'a [u8])> {
    let mut r = Cursor(datos);
    if r.corto()? != 1 {
        return Err(RLE_INVALIDO);
    }
    let tabla = r.tomar(h * 2)?;
    let mut total = 0usize;
    for t in tabla.chunks_exact(2) {
        let len = u16::from_be_bytes([t[0], t[1]]) as usize;
        if !(2 * w.div_ceil(128)..=2 * w).contains(&len) {
            return Err(RLE_INVALIDO);
        }
        total += len;
    }
    if total != r.0.len() {
        return Err(RLE_INVALIDO);
    }
    Ok((tabla, r.0))
}

/// Solo interpreta el subconjunto marcado que produce este módulo. Para un
/// PSD ajeno se mantiene la ruta habitual de lectura de la imagen compuesta.
pub fn leer_propio(bytes: &[u8], w: usize, h: usize) -> Result<Option<Vec<Leida>>, String> {
    // La cabecera tiene 26 bytes, seguidos de la longitud de la paleta vacía
    // y la longitud de recursos. No se buscan coincidencias en otros bloques.
    if !bytes.starts_with(b"8BPS") || !bytes.get(34..).is_some_and(|b| b.starts_with(RECURSO)) {
        return Ok(None);
    }
    if bytes.len() > PSD_MAX || !lado(w) || !lado(h) || w * h > LIENZO_MAX {
        return Err("El PSD de Recrear excede los límites de tamaño.".into());
    }
    let mut r = Cursor(bytes);
    r.exigir(b"8BPS\0\x01")?;
    r.exigir(&[0; 6])?;
    let canales = r.corto()?;
    if !matches!(canales, 3 | 4) || r.longitud()? != h || r.longitud()? != w {
        return Err(INVALIDO.into());
    }
    r.exigir(&[0, 8, 0, 3, 0, 0, 0, 0])?;
    if r.bloque()?.0 != RECURSO {
        return Err(INVALIDO.into());
    }
    let mut seccion = r.bloque()?;
    let mut info = seccion.bloque()?;
    let tam = info.0.len();
    seccion.exigir(&[0; 4])?;
    seccion.fin()?;
    r.exigir(&[0; 2])?;
    if r.0.len() != w * h * canales as usize || tam % 4 != 0 {
        return Err(INVALIDO.into());
    }

    let cantidad = info.corto()?;
    let n = cantidad.unsigned_abs() as usize;
    if !(1..=CAPAS_MAX).contains(&n) || (cantidad < 0) != (canales == 4) {
        return Err(INVALIDO.into());
    }
    let mut area = 0;
    let mut registros = Vec::with_capacity(n);
    for id in 1..=n {
        let (c, largos) = leer_registro(&mut info, id)?;
        area += c.w * c.h;
        if area > CAJAS_MAX {
            return Err("Las cajas de las capas del PSD superan los 64 megapíxeles.".into());
        }
        registros.push((c, largos));
    }
    let mut planos = Vec::with_capacity(n * 4);
    for (c, largos) in &registros {
        for &len in largos {
            planos.push(filas(info.tomar(len)?, c.w, c.h)?);
        }
    }
    if info.0.len() > 3 || info.0.iter().any(|&v| v != 0) {
        return Err(INVALIDO.into());
    }

    let mut capas = Vec::with_capacity(n);
    for ((mut c, _), bloque) in registros.into_iter().zip(planos.chunks_exact(4)) {
        let bytes = c.w * c.h * 4;
        c.rgba
            .try_reserve_exact(bytes)
            .map_err(|_| "Memoria insuficiente para las capas PSD.")?;
        c.rgba.resize(bytes, 0);
        for (canal, &(tabla, datos)) in [3, 0, 1, 2].into_iter().zip(bloque) {
            let mut pix = Cursor(datos);
            for (t, fila) in tabla.chunks_exact(2).zip(c.rgba.chunks_exact_mut(4 * c.w)) {
                let len = u16::from_be_bytes([t[0], t[1]]) as usize;
                desempaquetar(pix.tomar(len)?, fila, canal)?;
            }
            pix.fin()?;
        }
        if c.rgba
            .chunks_exact(4)
            .any(|p| p[3] == 0 && p[..3] != [0; 3])
        {
            return Err(INVALIDO.into());
        }
        capas.push(c);
    }
    Ok(Some(capas))
}
