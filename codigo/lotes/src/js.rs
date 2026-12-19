//! Lo que hace JavaScript y aquí hay que imitar: espacios de `\s`, `trim`, `Number(cadena)`, el orden de las claves de un
//! objeto, `JSON.parse` con los mensajes de error de V8 y `JSON.stringify`.

use std::collections::HashMap;

/// `\s` de JavaScript (WhiteSpace y LineTerminator).
pub fn es_ws(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}')
}
pub fn trim(s: &str) -> &str { s.trim_matches(es_ws) }
pub fn trim_ini(s: &str) -> &str { s.trim_start_matches(es_ws) }
/// `+e.getAttribute(n)`: null es 0.
pub fn numero_attr(v: Option<String>) -> f64 { match v { None => 0.0, Some(s) => numero(&s) } }

/// `Number(cadena)` (StringToNumber).
pub fn numero(s: &str) -> f64 {
    let t = trim(s);
    if t.is_empty() { return 0.0; }
    let b = t.as_bytes();
    if b.len() > 2 && b[0] == b'0' {
        let r = match b[1] { b'x' | b'X' => 16, b'o' | b'O' => 8, b'b' | b'B' => 2, _ => 0 };
        if r != 0 {
            let mut v = 0.0f64;
            for &c in &b[2..] { let d = (c as char).to_digit(r); match d { Some(d) => v = v * r as f64 + d as f64, None => return f64::NAN } }
            return v;
        }
    }
    let (signo, resto) = match b[0] { b'+' => (1.0, &t[1..]), b'-' => (-1.0, &t[1..]), _ => (1.0, t) };
    if resto == "Infinity" { return signo * f64::INFINITY; }
    // StrUnsignedDecimalLiteral: dígitos, punto y exponente; nada más
    let rb = resto.as_bytes(); let mut i = 0; let mut dig = 0;
    while i < rb.len() && rb[i].is_ascii_digit() { i += 1; dig += 1; }
    if i < rb.len() && rb[i] == b'.' { i += 1; while i < rb.len() && rb[i].is_ascii_digit() { i += 1; dig += 1; } }
    if dig == 0 { return f64::NAN; }
    if i < rb.len() && (rb[i] == b'e' || rb[i] == b'E') {
        let mut j = i + 1; if j < rb.len() && (rb[j] == b'+' || rb[j] == b'-') { j += 1; }
        let k = j; while j < rb.len() && rb[j].is_ascii_digit() { j += 1; }
        if j == k { return f64::NAN; }
        i = j;
    }
    if i != rb.len() { return f64::NAN; }
    let txt = if resto.starts_with('.') { format!("0{resto}") } else { resto.to_string() };
    let txt = if txt.ends_with('.') || txt.contains(".e") || txt.contains(".E") { txt.replacen('.', ".0", 1) } else { txt };
    signo * txt.parse::<f64>().unwrap_or(f64::NAN)
}

/// Un índice de array de JavaScript: "0" o un entero sin ceros delante, hasta 2^32 − 2.
fn indice(k: &str) -> Option<u64> {
    if k == "0" { return Some(0); }
    if k.is_empty() || k.len() > 10 || k.starts_with('0') || !k.bytes().all(|b| b.is_ascii_digit()) { return None; }
    let v: u64 = k.parse().ok()?;
    if v <= 4_294_967_294 { Some(v) } else { None }
}

/// Un objeto de JavaScript: las claves que son índices van primero, de menor a mayor; las demás, en el orden en que se
/// pusieron. Poner una clave que ya está cambia el valor y no el sitio.
#[derive(Clone, Debug, PartialEq)]
pub struct Obj<V> { claves: Vec<String>, vals: HashMap<String, V> }
impl<V> Default for Obj<V> { fn default() -> Self { Obj { claves: Vec::new(), vals: HashMap::new() } } }
impl<V> Obj<V> {
    pub fn nuevo() -> Self { Self::default() }
    pub fn pon(&mut self, k: String, v: V) {
        if !self.vals.contains_key(&k) {
            match indice(&k) {
                Some(n) => {
                    let pos = self.claves.iter().position(|c| match indice(c) { Some(m) => m > n, None => true }).unwrap_or(self.claves.len());
                    self.claves.insert(pos, k.clone());
                }
                None => self.claves.push(k.clone()),
            }
        }
        self.vals.insert(k, v);
    }
    pub fn get(&self, k: &str) -> Option<&V> { self.vals.get(k) }
    pub fn tiene(&self, k: &str) -> bool { self.vals.contains_key(k) }
    pub fn claves(&self) -> &[String] { &self.claves }
    pub fn pares(&self) -> impl Iterator<Item = (&String, &V)> { self.claves.iter().map(move |k| (k, &self.vals[k])) }
    pub fn len(&self) -> usize { self.claves.len() }
    pub fn is_empty(&self) -> bool { self.claves.is_empty() }
}

/// Las propiedades de Object.prototype: `k in objeto` las encuentra y su valor es una función.
pub fn de_prototipo(k: &str) -> Option<String> {
    match k {
        "constructor" => Some("function Object() { [native code] }".into()),
        "__defineGetter__" | "__defineSetter__" | "hasOwnProperty" | "__lookupGetter__" | "__lookupSetter__" | "isPrototypeOf"
        | "propertyIsEnumerable" | "toString" | "valueOf" | "toLocaleString" => Some(format!("function {k}() {{ [native code] }}")),
        "__proto__" => Some("[object Object]".into()),
        _ => None,
    }
}

/// Un valor de JSON. Las cadenas van en UTF-16, como en JavaScript (pueden llevar suplentes sueltos).
#[derive(Clone, Debug, PartialEq)]
pub enum J { Nulo, Bool(bool), Num(f64), Txt(Vec<u16>), Lista(Vec<J>), Obj(Obj<J>) }

pub fn u16_a_texto(s: &[u16]) -> String { String::from_utf16_lossy(s) }

/// `String(número)`.
pub fn num_str(x: f64) -> String { recrear_nucleo::jsm::num_str(x) }

/// JSON.stringify con el tope de pila de V8 (calibrado con Node 22: unos 4170 niveles).
pub fn stringify_tope(v: &J, out: &mut Vec<u16>, prof: usize) -> Result<(), String> {
    if prof > TOPE_STRINGIFY { return Err("Maximum call stack size exceeded".into()); }
    match v {
        J::Lista(a) => { out.push(b'[' as u16); for (i, x) in a.iter().enumerate() { if i > 0 { out.push(b',' as u16); } stringify_tope(x, out, prof + 1)?; } out.push(b']' as u16); Ok(()) }
        J::Obj(o) => {
            out.push(b'{' as u16);
            for (i, (k, x)) in o.pares().enumerate() { if i > 0 { out.push(b',' as u16); } let ku: Vec<u16> = k.encode_utf16().collect(); cita(&ku, out); out.push(b':' as u16); stringify_tope(x, out, prof + 1)?; }
            out.push(b'}' as u16); Ok(())
        }
        x => { stringify(x, out); Ok(()) }
    }
}
pub const TOPE_STRINGIFY: usize = 4170;
/// JSON.stringify (forma bien formada de V8: los suplentes sueltos salen como \udxxx).
pub fn stringify(v: &J, out: &mut Vec<u16>) {
    let lit = |out: &mut Vec<u16>, s: &str| out.extend(s.encode_utf16());
    match v {
        J::Nulo => lit(out, "null"),
        J::Bool(b) => lit(out, if *b { "true" } else { "false" }),
        J::Num(n) => lit(out, &if n.is_finite() { num_str(*n) } else { "null".into() }),
        J::Txt(s) => cita(s, out),
        J::Lista(a) => { out.push(b'[' as u16); for (i, x) in a.iter().enumerate() { if i > 0 { out.push(b',' as u16); } stringify(x, out); } out.push(b']' as u16); }
        J::Obj(o) => {
            out.push(b'{' as u16);
            for (i, (k, x)) in o.pares().enumerate() { if i > 0 { out.push(b',' as u16); } let ku: Vec<u16> = k.encode_utf16().collect(); cita(&ku, out); out.push(b':' as u16); stringify(x, out); }
            out.push(b'}' as u16);
        }
    }
}
/// Una cadena entre comillas como la escribe JSON.stringify.
pub fn cita(s: &[u16], out: &mut Vec<u16>) {
    out.push(b'"' as u16);
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        match c {
            0x22 => out.extend("\\\"".encode_utf16()), 0x5C => out.extend("\\\\".encode_utf16()),
            0x08 => out.extend("\\b".encode_utf16()), 0x0C => out.extend("\\f".encode_utf16()), 0x0A => out.extend("\\n".encode_utf16()),
            0x0D => out.extend("\\r".encode_utf16()), 0x09 => out.extend("\\t".encode_utf16()),
            c if c < 0x20 => out.extend(format!("\\u{c:04x}").encode_utf16()),
            0xD800..=0xDBFF if i + 1 < s.len() && (0xDC00..=0xDFFF).contains(&s[i + 1]) => { out.push(c); out.push(s[i + 1]); i += 1; }
            0xD800..=0xDFFF => out.extend(format!("\\u{c:04x}").encode_utf16()),
            c => out.push(c),
        }
        i += 1;
    }
    out.push(b'"' as u16);
}

// ---------- JSON.parse con los mensajes de V8
#[derive(Clone, Copy, PartialEq)]
enum Tok { Str, Num, LBrace, RBrace, LBrack, RBrack, True, False, Null, Colon, Comma, Ws, Illegal, Eos }
fn tok_de(c: Option<u16>) -> Tok {
    match c {
        None => Tok::Eos,
        Some(c) => match c {
            0x22 => Tok::Str, 0x2D | 0x30..=0x39 => Tok::Num, 0x7B => Tok::LBrace, 0x7D => Tok::RBrace, 0x5B => Tok::LBrack, 0x5D => Tok::RBrack,
            0x74 => Tok::True, 0x66 => Tok::False, 0x6E => Tok::Null, 0x3A => Tok::Colon, 0x2C => Tok::Comma,
            0x20 | 0x09 | 0x0A | 0x0D => Tok::Ws, _ => Tok::Illegal,
        },
    }
}
#[derive(Clone, Copy)]
enum Msg { PropORBrace, CommaORBrack, CommaORBrace, Colon, DQProp, Unterminated, BadEscape, BadUnicode, BadControl, NoNumMinus, ExpMissing, Fraction, NonWs }

struct P<'a> { s: &'a [u16], i: usize }
impl P<'_> {
    fn peek(&self) -> Option<u16> { self.s.get(self.i).copied() }
    fn ws(&mut self) { while let Some(c) = self.peek() { if matches!(c, 0x20 | 0x09 | 0x0A | 0x0D) { self.i += 1; } else { break; } } }
    fn lugar(&self) -> String {
        let (mut linea, mut ult) = (1usize, 0usize); let mut k = 0usize; let fin = self.i.min(self.s.len());
        while k < fin {
            if self.s[k] == 0x0D && k + 1 < fin && self.s[k + 1] == 0x0A { k += 1; }
            if self.s[k] == 0x0D || self.s[k] == 0x0A { linea += 1; ult = k + 1; }
            k += 1;
        }
        format!("at position {} (line {} column {})", self.i, linea, 1 + k - ult)
    }
    fn error(&self, t: Tok, m: Option<Msg>) -> String {
        let pos = self.lugar();
        if let Some(m) = m {
            let base = match m {
                Msg::PropORBrace => "Expected property name or '}' in JSON", Msg::CommaORBrack => "Expected ',' or ']' after array element in JSON",
                Msg::CommaORBrace => "Expected ',' or '}' after property value in JSON", Msg::Colon => "Expected ':' after property name in JSON",
                Msg::DQProp => "Expected double-quoted property name in JSON", Msg::Unterminated => "Unterminated string in JSON",
                Msg::BadEscape => "Bad escaped character in JSON", Msg::BadUnicode => "Bad Unicode escape in JSON",
                Msg::BadControl => "Bad control character in string literal in JSON", Msg::NoNumMinus => "No number after minus sign in JSON",
                Msg::ExpMissing => "Exponent part is missing a number in JSON", Msg::Fraction => "Unterminated fractional number in JSON",
                Msg::NonWs => "Unexpected non-whitespace character after JSON",
            };
            return format!("{base} {pos}");
        }
        match t {
            Tok::Eos => "Unexpected end of JSON input".into(),
            Tok::Num => format!("Unexpected number in JSON {pos}"),
            Tok::Str => format!("Unexpected string in JSON {pos}"),
            _ => {
                let fuente = u16_a_texto(self.s);
                if matches!(fuente.as_str(), "NaN" | "Infinity" | "undefined" | "[object Object]") { return format!("\"{fuente}\" is not valid JSON"); }
                let c = u16_a_texto(&self.s[self.i..self.i + 1]);
                let n = self.s.len(); let p = self.i;
                if n < 21 { format!("Unexpected token '{c}', \"{fuente}\" is not valid JSON") }
                else if p < 10 { format!("Unexpected token '{c}', \"{}\"... is not valid JSON", u16_a_texto(&self.s[..p + 10])) }
                else if p < n - 10 { format!("Unexpected token '{c}', ...\"{}\"... is not valid JSON", u16_a_texto(&self.s[p - 10..p + 10])) }
                else { format!("Unexpected token '{c}', ...\"{}\" is not valid JSON", u16_a_texto(&self.s[p - 10..])) }
            }
        }
    }
    fn mal_car(&self) -> String { let c = self.peek(); let t = match c { None => Tok::Eos, Some(c) if c <= 0xFF => tok_de(Some(c)), _ => Tok::Illegal }; self.error(t, None) }
    fn literal(&mut self, s: &str) -> Result<(), String> {
        let b: Vec<u16> = s.encode_utf16().collect();
        let resto = self.s.len() - self.i;
        if resto >= b.len() && self.s[self.i + 1..self.i + b.len()] == b[1..] { self.i += b.len(); return Ok(()); }
        self.i += 1;
        for k in 0..(b.len() - 1).min(resto - 1) { if b[1 + k] != self.s[self.i] { return Err(self.mal_car()); } self.i += 1; }
        Err(self.error(Tok::Eos, None))
    }
    fn cadena(&mut self) -> Result<Vec<u16>, String> {
        self.i += 1; let mut out = Vec::new();
        loop {
            let c = match self.peek() { None => return Err(self.error(Tok::Illegal, Some(Msg::Unterminated))), Some(c) => c };
            if c == 0x22 { self.i += 1; return Ok(out); }
            if c == 0x5C {
                self.i += 1;
                let e = self.peek();
                if e.is_none() { return Err(self.error(Tok::Eos, None)); }
                let v = match e {
                    Some(0x22) => 0x22, Some(0x5C) => 0x5C, Some(0x2F) => 0x2F, Some(0x62) => 0x08, Some(0x66) => 0x0C, Some(0x6E) => 0x0A,
                    Some(0x72) => 0x0D, Some(0x74) => 0x09,
                    Some(0x75) => {
                        let mut v: u32 = 0;
                        for _ in 0..4 { self.i += 1; let d = self.peek().and_then(|c| char::from_u32(c as u32)).and_then(|c| c.to_digit(16)); match d { Some(d) => v = v * 16 + d, None => return Err(self.error(Tok::Illegal, Some(Msg::BadUnicode))) } }
                        v as u16
                    }
                    _ => return Err(self.error(Tok::Illegal, Some(Msg::BadEscape))),
                };
                out.push(v); self.i += 1; continue;
            }
            if c < 0x20 { return Err(self.error(Tok::Illegal, Some(Msg::BadControl))); }
            out.push(c); self.i += 1;
        }
    }
    fn numero(&mut self) -> Result<f64, String> {
        let ini = self.i;
        let dig = |c: Option<u16>| matches!(c, Some(0x30..=0x39));
        if self.peek() == Some(0x2D) { self.i += 1; }
        if self.peek() == Some(0x30) {
            self.i += 1;
            if dig(self.peek()) { return Err(self.error(Tok::Num, None)); }
        } else {
            if !dig(self.peek()) { return Err(self.error(Tok::Illegal, Some(Msg::NoNumMinus))); }
            while dig(self.peek()) { self.i += 1; }
        }
        if self.peek() == Some(0x2E) {
            self.i += 1;
            if !dig(self.peek()) { return Err(self.error(Tok::Illegal, Some(Msg::Fraction))); }
            while dig(self.peek()) { self.i += 1; }
        }
        if matches!(self.peek(), Some(0x65) | Some(0x45)) {
            self.i += 1;
            if matches!(self.peek(), Some(0x2D) | Some(0x2B)) { self.i += 1; }
            if !dig(self.peek()) { return Err(self.error(Tok::Illegal, Some(Msg::ExpMissing))); }
            while dig(self.peek()) { self.i += 1; }
        }
        let t: String = self.s[ini..self.i].iter().map(|&c| c as u8 as char).collect();
        Ok(t.parse::<f64>().unwrap_or(f64::NAN))
    }
    fn valor(&mut self, prof: usize) -> Result<J, String> {
        if prof > 100_000 { return Err("Maximum call stack size exceeded".into()); }
        self.ws();
        match tok_de(self.peek()) {
            Tok::Str => Ok(J::Txt(self.cadena()?)),
            Tok::Num => Ok(J::Num(self.numero()?)),
            Tok::True => { self.literal("true")?; Ok(J::Bool(true)) }
            Tok::False => { self.literal("false")?; Ok(J::Bool(false)) }
            Tok::Null => { self.literal("null")?; Ok(J::Nulo) }
            Tok::LBrace => {
                self.i += 1; self.ws();
                let mut o: Obj<J> = Obj::nuevo();
                if self.peek() == Some(0x7D) { self.i += 1; return Ok(J::Obj(o)); }
                if self.peek() != Some(0x22) { return Err(self.error(tok_de(self.peek()), Some(Msg::PropORBrace))); }
                loop {
                    let k = self.cadena()?;
                    self.ws();
                    if self.peek() != Some(0x3A) { return Err(self.error(tok_de(self.peek()), Some(Msg::Colon))); }
                    self.i += 1;
                    let v = self.valor(prof + 1)?;
                    o.pon(u16_a_texto(&k), v);
                    self.ws();
                    match self.peek() {
                        Some(0x2C) => { self.i += 1; self.ws(); if self.peek() != Some(0x22) { return Err(self.error(tok_de(self.peek()), Some(Msg::DQProp))); } }
                        Some(0x7D) => { self.i += 1; return Ok(J::Obj(o)); }
                        c => return Err(self.error(tok_de(c), Some(Msg::CommaORBrace))),
                    }
                }
            }
            Tok::LBrack => {
                self.i += 1; self.ws();
                let mut a = Vec::new();
                if self.peek() == Some(0x5D) { self.i += 1; return Ok(J::Lista(a)); }
                loop {
                    a.push(self.valor(prof + 1)?);
                    self.ws();
                    match self.peek() {
                        Some(0x2C) => { self.i += 1; }
                        Some(0x5D) => { self.i += 1; return Ok(J::Lista(a)); }
                        c => return Err(self.error(tok_de(c), Some(Msg::CommaORBrack))),
                    }
                }
            }
            t => Err(self.error(t, None)),
        }
    }
}

/// JSON.parse(texto) con el mensaje de error que daría V8.
pub fn parse(s: &[u16]) -> Result<J, String> {
    let mut p = P { s, i: 0 };
    let v = p.valor(0)?;
    p.ws();
    if p.i < s.len() { return Err(p.error(Tok::Illegal, Some(Msg::NonWs))); }
    Ok(v)
}
