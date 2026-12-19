//! QR: el mismo codificador que la app web (`QRX` de index.html, tests/qr_paridad/qrx_node.js), que a su vez es el de
//! ReportLab (qrencoder.py, de Kazuhiko Arase, licencia MIT) traducido línea a línea: mismo modo (numérico, alfanumérico o
//! bytes UTF-8), misma versión, misma máscara y la misma puntuación de máscaras (con su regla 3 vertical que nunca suma).

const RS: [&[u32]; 160] = [&[1, 26, 19], &[1, 26, 16], &[1, 26, 13], &[1, 26, 9], &[1, 44, 34], &[1, 44, 28], &[1, 44, 22], &[1, 44, 16], &[1, 70, 55], &[1, 70, 44], &[2, 35, 17], &[2, 35, 13], &[1, 100, 80], &[2, 50, 32], &[2, 50, 24], &[4, 25, 9], &[1, 134, 108], &[2, 67, 43], &[2, 33, 15, 2, 34, 16], &[2, 33, 11, 2, 34, 12], &[2, 86, 68], &[4, 43, 27], &[4, 43, 19], &[4, 43, 15], &[2, 98, 78], &[4, 49, 31], &[2, 32, 14, 4, 33, 15], &[4, 39, 13, 1, 40, 14], &[2, 121, 97], &[2, 60, 38, 2, 61, 39], &[4, 40, 18, 2, 41, 19], &[4, 40, 14, 2, 41, 15], &[2, 146, 116], &[3, 58, 36, 2, 59, 37], &[4, 36, 16, 4, 37, 17], &[4, 36, 12, 4, 37, 13], &[2, 86, 68, 2, 87, 69], &[4, 69, 43, 1, 70, 44], &[6, 43, 19, 2, 44, 20], &[6, 43, 15, 2, 44, 16], &[4, 101, 81], &[1, 80, 50, 4, 81, 51], &[4, 50, 22, 4, 51, 23], &[3, 36, 12, 8, 37, 13], &[2, 116, 92, 2, 117, 93], &[6, 58, 36, 2, 59, 37], &[4, 46, 20, 6, 47, 21], &[7, 42, 14, 4, 43, 15], &[4, 133, 107], &[8, 59, 37, 1, 60, 38], &[8, 44, 20, 4, 45, 21], &[12, 33, 11, 4, 34, 12], &[3, 145, 115, 1, 146, 116], &[4, 64, 40, 5, 65, 41], &[11, 36, 16, 5, 37, 17], &[11, 36, 12, 5, 37, 13], &[5, 109, 87, 1, 110, 88], &[5, 65, 41, 5, 66, 42], &[5, 54, 24, 7, 55, 25], &[11, 36, 12], &[5, 122, 98, 1, 123, 99], &[7, 73, 45, 3, 74, 46], &[15, 43, 19, 2, 44, 20], &[3, 45, 15, 13, 46, 16], &[1, 135, 107, 5, 136, 108], &[10, 74, 46, 1, 75, 47], &[1, 50, 22, 15, 51, 23], &[2, 42, 14, 17, 43, 15], &[5, 150, 120, 1, 151, 121], &[9, 69, 43, 4, 70, 44], &[17, 50, 22, 1, 51, 23], &[2, 42, 14, 19, 43, 15], &[3, 141, 113, 4, 142, 114], &[3, 70, 44, 11, 71, 45], &[17, 47, 21, 4, 48, 22], &[9, 39, 13, 16, 40, 14], &[3, 135, 107, 5, 136, 108], &[3, 67, 41, 13, 68, 42], &[15, 54, 24, 5, 55, 25], &[15, 43, 15, 10, 44, 16], &[4, 144, 116, 4, 145, 117], &[17, 68, 42], &[17, 50, 22, 6, 51, 23], &[19, 46, 16, 6, 47, 17], &[2, 139, 111, 7, 140, 112], &[17, 74, 46], &[7, 54, 24, 16, 55, 25], &[34, 37, 13], &[4, 151, 121, 5, 152, 122], &[4, 75, 47, 14, 76, 48], &[11, 54, 24, 14, 55, 25], &[16, 45, 15, 14, 46, 16], &[6, 147, 117, 4, 148, 118], &[6, 73, 45, 14, 74, 46], &[11, 54, 24, 16, 55, 25], &[30, 46, 16, 2, 47, 17], &[8, 132, 106, 4, 133, 107], &[8, 75, 47, 13, 76, 48], &[7, 54, 24, 22, 55, 25], &[22, 45, 15, 13, 46, 16], &[10, 142, 114, 2, 143, 115], &[19, 74, 46, 4, 75, 47], &[28, 50, 22, 6, 51, 23], &[33, 46, 16, 4, 47, 17], &[8, 152, 122, 4, 153, 123], &[22, 73, 45, 3, 74, 46], &[8, 53, 23, 26, 54, 24], &[12, 45, 15, 28, 46, 16], &[3, 147, 117, 10, 148, 118], &[3, 73, 45, 23, 74, 46], &[4, 54, 24, 31, 55, 25], &[11, 45, 15, 31, 46, 16], &[7, 146, 116, 7, 147, 117], &[21, 73, 45, 7, 74, 46], &[1, 53, 23, 37, 54, 24], &[19, 45, 15, 26, 46, 16], &[5, 145, 115, 10, 146, 116], &[19, 75, 47, 10, 76, 48], &[15, 54, 24, 25, 55, 25], &[23, 45, 15, 25, 46, 16], &[13, 145, 115, 3, 146, 116], &[2, 74, 46, 29, 75, 47], &[42, 54, 24, 1, 55, 25], &[23, 45, 15, 28, 46, 16], &[17, 145, 115], &[10, 74, 46, 23, 75, 47], &[10, 54, 24, 35, 55, 25], &[19, 45, 15, 35, 46, 16], &[17, 145, 115, 1, 146, 116], &[14, 74, 46, 21, 75, 47], &[29, 54, 24, 19, 55, 25], &[11, 45, 15, 46, 46, 16], &[13, 145, 115, 6, 146, 116], &[14, 74, 46, 23, 75, 47], &[44, 54, 24, 7, 55, 25], &[59, 46, 16, 1, 47, 17], &[12, 151, 121, 7, 152, 122], &[12, 75, 47, 26, 76, 48], &[39, 54, 24, 14, 55, 25], &[22, 45, 15, 41, 46, 16], &[6, 151, 121, 14, 152, 122], &[6, 75, 47, 34, 76, 48], &[46, 54, 24, 10, 55, 25], &[2, 45, 15, 64, 46, 16], &[17, 152, 122, 4, 153, 123], &[29, 74, 46, 14, 75, 47], &[49, 54, 24, 10, 55, 25], &[24, 45, 15, 46, 46, 16], &[4, 152, 122, 18, 153, 123], &[13, 74, 46, 32, 75, 47], &[48, 54, 24, 14, 55, 25], &[42, 45, 15, 32, 46, 16], &[20, 147, 117, 4, 148, 118], &[40, 75, 47, 7, 76, 48], &[43, 54, 24, 22, 55, 25], &[10, 45, 15, 67, 46, 16], &[19, 148, 118, 6, 149, 119], &[18, 75, 47, 31, 76, 48], &[34, 54, 24, 34, 55, 25], &[20, 45, 15, 61, 46, 16]];
const POS: [&[usize]; 40] = [&[], &[6, 18], &[6, 22], &[6, 26], &[6, 30], &[6, 34], &[6, 22, 38], &[6, 24, 42], &[6, 26, 46], &[6, 28, 50], &[6, 30, 54], &[6, 32, 58], &[6, 34, 62], &[6, 26, 46, 66], &[6, 26, 48, 70], &[6, 26, 50, 74], &[6, 30, 54, 78], &[6, 30, 56, 82], &[6, 30, 58, 86], &[6, 34, 62, 90], &[6, 28, 50, 72, 94], &[6, 26, 50, 74, 98], &[6, 30, 54, 78, 102], &[6, 28, 54, 80, 106], &[6, 32, 58, 84, 110], &[6, 30, 58, 86, 114], &[6, 34, 62, 90, 118], &[6, 26, 50, 74, 98, 122], &[6, 30, 54, 78, 102, 126], &[6, 26, 52, 78, 104, 130], &[6, 30, 56, 82, 108, 134], &[6, 34, 60, 86, 112, 138], &[6, 30, 58, 86, 114, 142], &[6, 34, 62, 90, 118, 146], &[6, 30, 54, 78, 102, 126, 150], &[6, 24, 50, 76, 102, 128, 154], &[6, 28, 54, 80, 106, 132, 158], &[6, 32, 58, 84, 110, 136, 162], &[6, 26, 54, 82, 110, 138, 166], &[6, 30, 58, 86, 114, 142, 170]];

fn tablas() -> &'static ([i32; 256], [i32; 256]) {
    static T: std::sync::OnceLock<([i32; 256], [i32; 256])> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let (mut e, mut l) = ([0i32; 256], [0i32; 256]);
        for i in 0..8 { e[i] = 1 << i; }
        for i in 8..256 { e[i] = e[i - 4] ^ e[i - 5] ^ e[i - 6] ^ e[i - 8]; }
        for i in 0..255 { l[e[i] as usize] = i as i32; }
        (e, l)
    })
}
fn gexp(mut n: i32) -> i32 { while n < 0 { n += 255; } while n >= 256 { n -= 255; } tablas().0[n as usize] }
fn glog(n: i32) -> Result<i32, String> { if n < 1 { return Err(format!("glog({n})")); } Ok(tablas().1[n as usize]) }
fn poly(num: &[i32], shift: usize) -> Vec<i32> { let mut o = 0; while o < num.len() && num[o] == 0 { o += 1; } let mut r = num[o..].to_vec(); r.extend(std::iter::repeat_n(0, shift)); r }
fn pmul(a: &[i32], e: &[i32]) -> Result<Vec<i32>, String> {
    let mut num = vec![0i32; a.len() + e.len() - 1];
    for i in 0..a.len() { for j in 0..e.len() { num[i + j] ^= gexp(glog(a[i])? + glog(e[j])?); } }
    Ok(poly(&num, 0))
}
fn pmod(mut a: Vec<i32>, e: &[i32]) -> Result<Vec<i32>, String> {
    while a.len() >= e.len() {
        let ratio = glog(a[0])? - glog(e[0])?; let mut num = Vec::with_capacity(a.len());
        for i in 0..e.len() { num.push(a[i] ^ gexp(glog(e[i])? + ratio)); }
        for i in e.len()..a.len() { num.push(a[i]); }
        a = poly(&num, 0);
    }
    Ok(a)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ecc { L, M, Q, H }
impl Ecc {
    pub fn de(s: &str) -> Option<Ecc> { Some(match s { "L" => Ecc::L, "M" => Ecc::M, "Q" => Ecc::Q, "H" => Ecc::H, _ => return None }) }
    fn ecl(self) -> u32 { match self { Ecc::L => 1, Ecc::M => 0, Ecc::Q => 3, Ecc::H => 2 } }
    fn row(self) -> usize { match self { Ecc::L => 0, Ecc::M => 1, Ecc::Q => 2, Ecc::H => 3 } }
}
struct Bloque { total: usize, data: usize }
fn blocks(v: usize, ecc: Ecc) -> Vec<Bloque> {
    let t = RS[(v - 1) * 4 + ecc.row()]; let mut out = Vec::new();
    for i in 0..t.len() / 3 { for _ in 0..t[i * 3] { out.push(Bloque { total: t[i * 3 + 1] as usize, data: t[i * 3 + 2] as usize }); } }
    out
}
const ALNUM: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:";
struct Seg { mode: u32, lb: [usize; 3], bits: &'static [usize], chars: &'static str, data: Vec<u32> }
fn lenbits(lb: &[usize; 3], v: usize) -> usize { if v < 10 { lb[0] } else if v < 27 { lb[1] } else { lb[2] } }
fn segment(text: &str) -> Seg {
    if text.chars().all(|c| c.is_ascii_digit()) { return Seg { mode: 1, lb: [10, 12, 14], bits: &[4, 3, 3], chars: "0123456789", data: text.chars().map(|c| c as u32).collect() }; }
    if text.chars().all(|c| c == '-' || c.is_ascii_digit() || c.is_ascii_uppercase() || " $%*+./:".contains(c)) { return Seg { mode: 2, lb: [9, 11, 13], bits: &[6, 5], chars: ALNUM, data: text.chars().map(|c| c as u32).collect() }; }
    Seg { mode: 4, lb: [8, 16, 16], bits: &[8], chars: "", data: text.as_bytes().iter().map(|&b| b as u32).collect() }
}
fn bitlen(bits: &[usize], n: usize) -> usize { let q = n / bits.len(); let r = n % bits.len(); q * bits.iter().sum::<usize>() + bits[..r].iter().sum::<usize>() }
fn fits(s: &Seg, ecc: Ecc, v: usize) -> bool { let tot: usize = blocks(v, ecc).iter().map(|b| b.data).sum(); 4 + lenbits(&s.lb, v) + bitlen(s.bits, s.data.len()) <= tot * 8 }
fn version(s: &Seg, ecc: Ecc) -> usize { let mut v = 1; while v < 40 { if fits(s, ecc, v) { break; } v += 1; } v.min(39) }

struct BitBuf { buf: Vec<i32>, n: usize }
impl BitBuf {
    fn bit(&mut self, on: bool) { let i = self.n >> 3; if self.buf.len() <= i { self.buf.push(0); } if on { self.buf[i] |= 0x80 >> (self.n % 8); } self.n += 1; }
    fn put(&mut self, num: i64, len: usize) { for i in 0..len { let sh = ((len - i - 1) as u32) & 31; self.bit((((num as i32) >> sh) & 1) == 1); } }
}
fn create_data(v: usize, ecc: Ecc, s: &Seg) -> Result<Vec<i32>, String> {
    let rs = blocks(v, ecc); let mut b = BitBuf { buf: Vec::new(), n: 0 };
    b.put(s.mode as i64, 4); b.put(s.data.len() as i64, lenbits(&s.lb, v));
    if s.mode == 4 { for &c in &s.data { b.put(c as i64, 8); } }
    else {
        let chars: Vec<char> = s.chars.chars().collect(); let mut i = 0;
        while i < s.data.len() {
            let (mut n, mut bits) = (0i64, 0usize);
            let mut k = 0; while k < s.bits.len() && i + k < s.data.len() { let ix = chars.iter().position(|&c| c as u32 == s.data[i + k]).map(|p| p as i64).unwrap_or(-1); n = n * chars.len() as i64 + ix; bits += s.bits[k]; k += 1; }
            b.put(n, bits); i += s.bits.len();
        }
    }
    let tot: usize = rs.iter().map(|x| x.data).sum();
    if b.n > tot * 8 { return Err("El dato no cabe en un QR de esta versión.".into()); }
    if b.n + 4 <= tot * 8 { b.put(0, 4); }
    while b.n % 8 != 0 { b.bit(false); }
    loop { if b.n >= tot * 8 { break; } b.put(0xEC, 8); if b.n >= tot * 8 { break; } b.put(0x11, 8); }
    let mut off = 0; let (mut dc, mut ec): (Vec<Vec<i32>>, Vec<Vec<i32>>) = (Vec::new(), Vec::new());
    for bl in &rs {
        let d: Vec<i32> = b.buf[off.min(b.buf.len())..(off + bl.data).min(b.buf.len())].to_vec(); off += bl.data;
        let mut g = vec![1]; for i in 0..bl.total - bl.data { g = pmul(&g, &[1, gexp(i as i32)])?; }
        let m = pmod(poly(&d, g.len() - 1), &g)?; let (rl, ml) = (g.len() as i64 - 1, m.len() as i64);
        let mut e = Vec::new(); let mut i = ml - rl; while i < ml { e.push(if i >= 0 { m[i as usize] } else { 0 }); i += 1; }
        dc.push(d); ec.push(e);
    }
    let mut out = Vec::new();
    let mx = |a: &Vec<Vec<i32>>| a.iter().map(|x| x.len()).max().unwrap_or(0);
    for i in 0..mx(&dc) { for d in &dc { if i < d.len() { out.push(d[i]); } } }
    for i in 0..mx(&ec) { for e in &ec { if i < e.len() { out.push(e[i]); } } }
    Ok(out)
}
fn digit(mut d: i64) -> i64 { let mut n = 0; while d != 0 { n += 1; d = (d as f64 / 2.0).floor() as i64; } n }
const G15: i64 = 0b10100110111; const G18: i64 = 0b1111100100101; const G15M: i64 = 0b101010000010010;
fn js_shl(a: i64, b: i64) -> i64 { ((a as i32).wrapping_shl((b as u32) & 31)) as i64 }
fn bch_info(data: i64) -> i64 { let mut d = data * 1024; while digit(d) - digit(G15) >= 0 { d = ((d as i32) ^ (js_shl(G15, digit(d) - digit(G15)) as i32)) as i64; } (((js_shl(data, 10)) as i32 | d as i32) ^ G15M as i32) as i64 }
fn bch_num(data: i64) -> i64 { let mut d = js_shl(data, 12); while digit(d) - digit(G18) >= 0 { d = ((d as i32) ^ (js_shl(G18, digit(d) - digit(G18)) as i32)) as i64; } (js_shl(data, 12) as i32 | d as i32) as i64 }
fn mascara(m: usize, i: usize, j: usize) -> bool {
    match m { 0 => (i + j) % 2 == 0, 1 => i % 2 == 0, 2 => j % 3 == 0, 3 => (i + j) % 3 == 0, 4 => (i / 2 + j / 3) % 2 == 0,
        5 => (i * j) % 2 + (i * j) % 3 == 0, 6 => ((i * j) % 2 + (i * j) % 3) % 2 == 0, _ => ((i * j) % 3 + (i + j) % 2) % 2 == 0 }
}
const PROBE: [[u8; 7]; 7] = [[1, 1, 1, 1, 1, 1, 1], [1, 0, 0, 0, 0, 0, 1], [1, 0, 1, 1, 1, 0, 1], [1, 0, 1, 1, 1, 0, 1], [1, 0, 1, 1, 1, 0, 1], [1, 0, 0, 0, 0, 0, 1], [1, 1, 1, 1, 1, 1, 1]];
const ADJ: [[u8; 5]; 5] = [[1, 1, 1, 1, 1], [1, 0, 0, 0, 1], [1, 0, 1, 0, 1], [1, 0, 0, 0, 1], [1, 1, 1, 1, 1]];
fn data_pos(v: usize, n: usize) -> Vec<(usize, usize)> {
    let mut cols = Vec::new(); let mut c = n as i64 - 1; while c > 6 { cols.push(c as usize); c -= 2; } let mut c: i64 = 5; while c > 0 { cols.push(c as usize); c -= 2; }
    let mut rows: [Vec<usize>; 3] = [(9..n - 8).collect(), (0..6).chain(7..n).collect(), (9..n).collect()];
    let mut rrows: [Vec<usize>; 3] = rows.clone().map(|mut r| { r.reverse(); r });
    let mut pp = std::collections::HashSet::new(); for &p in POS[v - 1] { for d in -2i64..=2 { pp.insert(p as i64 + d); } }
    let maxpos = n as i64 - 11; let mut out = Vec::new();
    for &col in &cols {
        std::mem::swap(&mut rows, &mut rrows);
        let ri = if col <= 8 { 0 } else if col >= n - 8 { 2 } else { 1 };
        for &row in &rows[ri] { for k in 0..2 {
            let c = col as i64 - k; let (r, ci) = (row as i64, c);
            if v >= 7 { if r < 6 && ci >= n as i64 - 11 { continue; } else if (col as i64) < 6 && r >= n as i64 - 11 { continue; } }
            if pp.contains(&r) && pp.contains(&ci) { if !((r < 11 && (ci < 11 || ci > maxpos)) || (ci < 11 && (r < 11 || r > maxpos))) { continue; } }
            out.push((c as usize, row));
        } }
    }
    out
}
fn build(v: usize, ecc: Ecc, data: &[i32], mask: usize, test: bool, pos_datos: &[(usize, usize)]) -> Vec<Vec<bool>> {
    let n = v * 4 + 17; let mut m = vec![vec![false; n]; n];
    let mut probe = |m: &mut Vec<Vec<bool>>, row: usize, col: usize| { for r in 0..7 { for c in 0..7 { m[row + r][col + c] = PROBE[r][c] != 0; } } };
    probe(&mut m, 0, 0); probe(&mut m, n - 7, 0); probe(&mut m, 0, n - 7);
    let pos = POS[v - 1]; let mp = n - 8;
    for &row in pos { for &col in pos { if col <= 8 && (row <= 8 || row >= mp) { continue; } else if col >= mp && row <= 8 { continue; } for r in 0..5 { for c in 0..5 { m[row + r - 2][col + c - 2] = ADJ[r][c] != 0; } } } }
    for r in 8..n - 8 { m[r][6] = r % 2 == 0; }
    for c in 8..n - 8 { m[6][c] = (c - 8) % 2 == 0; }
    let bits = bch_info(((ecc.ecl() << 3) | mask as u32) as i64);
    for i in 0..15 { let on = !test && ((bits >> i) & 1) == 1; if i < 6 { m[i][8] = on; } else if i < 8 { m[i + 1][8] = on; } else { m[n - 15 + i][8] = on; } }
    for i in 0..15 { let on = !test && ((bits >> i) & 1) == 1; if i < 8 { m[8][n - i - 1] = on; } else if i < 9 { m[8][15 - i - 1 + 1] = on; } else { m[8][15 - i - 1] = on; } }
    m[n - 8][8] = !test;
    if v >= 7 { let b = bch_num(v as i64); for i in 0..18 { let on = !test && ((b >> i) & 1) == 1; m[i / 3][i % 3 + n - 11] = on; } for i in 0..18 { let on = !test && ((b >> i) & 1) == 1; m[i % 3 + n - 11][i / 3] = on; } }
    for (k, &(col, row)) in pos_datos.iter().enumerate() { let dark = data.get(k >> 3).is_some_and(|&byte| ((byte >> (7 - (k & 7))) & 1) == 1); m[row][col] = dark != mascara(mask, row, col); }
    m
}
fn rule1(rows: &[Vec<bool>]) -> i64 {
    let mut score = 0i64; let mut last: Vec<i64> = vec![0]; let mut last_row: Option<&Vec<bool>> = None;
    for row in rows {
        if let Some(lr) = last_row {
            let ch: Vec<bool> = row.iter().zip(lr.iter()).map(|(a, b)| a != b).collect();
            let l = ch.len().max(last.len()); let mut nl = Vec::with_capacity(l);
            for i in 0..l { let a = i < ch.len() && ch[i]; let b = if i < last.len() { last[i] } else { 0 }; if b >= 4 && a { score += b - 1; } nl.push(if a { 0 } else { b + 1 }); }
            last = nl;
        }
        last_row = Some(row);
    }
    for &b in &last { if b >= 4 { score += b - 1; } }
    score
}
fn rule2(m: &[Vec<bool>]) -> i64 { let mut s = 0; for r in 1..m.len() { let (row, up) = (&m[r], &m[r - 1]); for c in 1..row.len() { if row[c] == up[c] && up[c] == row[c - 1] && row[c - 1] == up[c - 1] { s += 3; } } } s }
const PAT: [bool; 11] = [true, false, true, true, true, false, true, false, false, false, false];
fn rule3(rows: &[Vec<bool>]) -> i64 { let mut s = 0; for row in rows { let mut j = 0i64; let mj = row.len() as i64 - PAT.len() as i64; while j < mj { let eq = (0..PAT.len()).all(|k| row[j as usize + k] == PAT[k]); if eq { s += 40; j += PAT.len() as i64; } else { j += 1; } } } s }
fn rule4(m: &[Vec<bool>]) -> i64 { let cells = (m.len() * m.len()) as i64; let cnt = m.iter().flatten().filter(|&&v| v).count() as i64; 10 * (((100 * cnt) as f64 / cells as f64).floor() as i64 - 50).abs().div_euclid(5) }
fn transpose(m: &[Vec<bool>]) -> Vec<Vec<bool>> { (0..m[0].len()).map(|c| m.iter().map(|r| r[c]).collect()).collect() }
fn lost(m: &[Vec<bool>]) -> i64 { let t = transpose(m); rule1(m) + rule1(&t) + rule2(m) + rule3(m) + rule4(m) }

pub struct Qr { pub version: usize, pub n: usize, pub mask: usize, pub mode: u32, pub modules: Vec<Vec<bool>> }

/// `QRX.encode(text, ecc, v)`: v = None, la versión mínima.
pub fn encode(text: &str, ecc: Ecc, v: Option<usize>) -> Result<Qr, String> {
    let s = segment(text);
    let v = match v {
        None => { let v = version(&s, ecc); if !fits(&s, ecc, v) { return Err("El dato es demasiado largo para un QR.".into()); } v }
        Some(v) => { if !(1..=40).contains(&v) || !fits(&s, ecc, v) { return Err(format!("No cabe en la versión {v}.")); } v }
    };
    let data = create_data(v, ecc, &s)?; let pd = data_pos(v, v * 4 + 17);
    let (mut best, mut bl) = (0usize, 0i64);
    for i in 0..8 { let sc = lost(&build(v, ecc, &data, i, true, &pd)); if i == 0 || bl > sc { bl = sc; best = i; } }
    let modules = build(v, ecc, &data, best, false, &pd);
    Ok(Qr { version: v, n: v * 4 + 17, mask: best, mode: s.mode, modules })
}

/// capacity(v, ecc, kind): cuántos caracteres caben en una versión (kind: "num", "alnum" o bytes).
pub fn capacity(v: usize, ecc: Ecc, kind: &str) -> usize {
    let tot: usize = blocks(v, ecc).iter().map(|b| b.data).sum::<usize>() * 8;
    let (lb, bits): ([usize; 3], &[usize]) = match kind { "num" => ([10, 12, 14], &[4, 3, 3]), "alnum" => ([9, 11, 13], &[6, 5]), _ => ([8, 16, 16], &[8]) };
    let need = |n: usize| 4 + lenbits(&lb, v) + bitlen(bits, n);
    let (mut lo, mut hi) = (0usize, 8000usize);
    while lo < hi { let m = (lo + hi + 1) >> 1; if need(m) <= tot { lo = m; } else { hi = m - 1; } }
    lo
}
/// versionFor(len, ecc): la primera versión donde cabe (39 si no cabe en ninguna, como la web).
pub fn version_for(len: f64, ecc: Ecc, kind: &str) -> usize { for v in 1..40 { if capacity(v, ecc, kind) as f64 >= len { return v; } } 39 }
/// n4: un número con 4 decimales como lo escribe la web.
pub fn n4(v: f64) -> String { recrear_nucleo::jsm::num_str(recrear_nucleo::jsm::round(v * 1e4) / 1e4) }
/// pathD(M, x, y, m, N): un solo trazado con los módulos oscuros, tramos horizontales unidos.
pub fn path_d(m: &[Vec<bool>], x: f64, y: f64, md: f64, f: &dyn Fn(f64) -> String) -> String {
    let n = m.len(); let mut d = String::new();
    for r in 0..n {
        let mut c = 0;
        while c < n {
            if !m[r][c] { c += 1; continue; }
            let mut e = c; while e < n && m[r][e] { e += 1; }
            d.push_str(&format!("M{} {}H{}V{}H{}Z", f(x + c as f64 * md), f(y + r as f64 * md), f(x + e as f64 * md), f(y + (r + 1) as f64 * md), f(x + c as f64 * md)));
            c = e;
        }
    }
    d
}
/// El formateador por defecto de pathD: String(+v.toFixed(4)).
pub fn fijo4(v: f64) -> String { let s = recrear_nucleo::jsm::to_fixed(v, 4); recrear_nucleo::jsm::num_str(s.parse::<f64>().unwrap_or(f64::NAN)) }
