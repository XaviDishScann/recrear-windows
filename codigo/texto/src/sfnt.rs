//! Retocar una fuente TrueType u OpenType sin tocar sus letras: cambiar su mapa de caracteres (la tabla «cmap»).
//! Las fuentes incrustadas en un PDF suelen venir como subconjunto con un mapa que va de códigos del PDF a letras
//! (o sin mapa); pdf.js las rehace con un mapa de Unicode para poder escribir con ellas, y aquí se hace lo mismo:
//! cada carácter (sacado del ToUnicode o de la codificación del PDF) apunta a su letra de la propia fuente.

fn be16(b: &[u8], o: usize) -> Option<u16> { Some(u16::from_be_bytes([*b.get(o)?, *b.get(o + 1)?])) }
fn be32(b: &[u8], o: usize) -> Option<u32> { Some(u32::from_be_bytes([*b.get(o)?, *b.get(o + 1)?, *b.get(o + 2)?, *b.get(o + 3)?])) }

/// Una tabla cmap con una subtabla de formato 12 (todo Unicode) para (3,10) y (0,4).
fn cmap(pares: &[(u32, u32)]) -> Vec<u8> {
    let mut p: Vec<(u32, u32)> = pares.to_vec(); p.sort(); p.dedup_by_key(|x| x.0);
    // grupos de caracteres seguidos con letras seguidas
    let mut g: Vec<(u32, u32, u32)> = vec![];
    for &(c, gid) in &p { match g.last_mut() { Some(l) if c == l.1 + 1 && gid == l.2 + (c - l.0) => l.1 = c, _ => g.push((c, c, gid)) } }
    let mut sub = vec![]; let len = 16 + 12 * g.len() as u32;
    sub.extend(12u16.to_be_bytes()); sub.extend(0u16.to_be_bytes()); sub.extend(len.to_be_bytes()); sub.extend(0u32.to_be_bytes()); sub.extend((g.len() as u32).to_be_bytes());
    for (a, b, gid) in g { sub.extend(a.to_be_bytes()); sub.extend(b.to_be_bytes()); sub.extend(gid.to_be_bytes()); }
    let mut t = vec![]; t.extend(0u16.to_be_bytes()); t.extend(2u16.to_be_bytes());
    let off = 4 + 8 * 2u32;
    for (pl, en) in [(0u16, 4u16), (3, 10)] { t.extend(pl.to_be_bytes()); t.extend(en.to_be_bytes()); t.extend(off.to_be_bytes()); }
    t.extend(sub); t
}
fn suma(b: &[u8]) -> u32 { let mut s = 0u32; for c in b.chunks(4) { let mut w = [0u8; 4]; w[..c.len()].copy_from_slice(c); s = s.wrapping_add(u32::from_be_bytes(w)); } s }

/// La fuente con su mapa de caracteres cambiado por `pares` (carácter, letra). None si no es TrueType u OpenType.
pub fn con_cmap(font: &[u8], pares: &[(u32, u32)]) -> Option<Vec<u8>> {
    if pares.is_empty() { return None; }
    let tag = be32(font, 0)?;
    if !matches!(tag, 0x0001_0000 | 0x4F54_544F | 0x7472_7565) { return None; }
    let n = be16(font, 4)? as usize;
    let mut tablas: Vec<([u8; 4], Vec<u8>)> = vec![];
    for i in 0..n {
        let r = 12 + 16 * i; let t: [u8; 4] = font.get(r..r + 4)?.try_into().ok()?;
        let (o, l) = (be32(font, r + 8)? as usize, be32(font, r + 12)? as usize);
        if &t == b"cmap" || &t == b"DSIG" { continue; }
        let mut d = font.get(o..o + l)?.to_vec();
        if &t == b"head" && d.len() >= 12 { d[8..12].copy_from_slice(&[0; 4]); }
        tablas.push((t, d));
    }
    tablas.push((*b"cmap", cmap(pares)));
    tablas.sort_by_key(|x| x.0);
    let nt = tablas.len() as u16; let mut es = 1u16; let mut lg = 0u16; while es * 2 <= nt { es *= 2; lg += 1; }
    let mut out = vec![]; out.extend(tag.to_be_bytes()); out.extend(nt.to_be_bytes()); out.extend((es * 16).to_be_bytes()); out.extend(lg.to_be_bytes()); out.extend((nt * 16 - es * 16).to_be_bytes());
    let mut off = 12 + 16 * tablas.len(); let mut cuerpo = vec![];
    for (t, d) in &tablas {
        out.extend(t); out.extend(suma(d).to_be_bytes()); out.extend((off as u32).to_be_bytes()); out.extend((d.len() as u32).to_be_bytes());
        cuerpo.extend(d); while cuerpo.len() % 4 != 0 { cuerpo.push(0); } off = 12 + 16 * tablas.len() + cuerpo.len();
    }
    out.extend(cuerpo);
    // checkSumAdjustment del head
    let ajuste = 0xB1B0_AFBAu32.wrapping_sub(suma(&out));
    let mut pos = 12; for i in 0..tablas.len() { let r = 12 + 16 * i; if &out[r..r + 4] == b"head" { pos = be32(&out, r + 8)? as usize + 8; } }
    if pos + 4 <= out.len() { out[pos..pos + 4].copy_from_slice(&ajuste.to_be_bytes()); }
    Some(out)
}
