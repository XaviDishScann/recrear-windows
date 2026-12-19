//! Lo que usa la web de `new DOMParser().parseFromString(t, 'application/xml')`: elementos con su nombre local, sus
//! atributos y su texto. XML bien formado, con espacios de nombres. Si el XML está mal formado, el árbol se queda con lo
//! leído hasta el primer error (Chrome hace lo mismo y añade un aviso `parsererror` que aquí no importa).

pub enum Nodo {
    Doc { hijos: Vec<usize> },
    Elem { qname: String, local: String, attrs: Vec<(String, String, String)>, hijos: Vec<usize>, padre: usize },
    Texto { t: String, padre: usize },
}
pub struct Doc { pub nodos: Vec<Nodo>, pub error: bool }

impl Doc {
    pub fn raiz_doc(&self) -> usize { 0 }
    fn hijos(&self, n: usize) -> &[usize] { match &self.nodos[n] { Nodo::Doc { hijos } | Nodo::Elem { hijos, .. } => hijos, _ => &[] } }
    fn padre(&self, n: usize) -> Option<usize> { match &self.nodos[n] { Nodo::Elem { padre, .. } | Nodo::Texto { padre, .. } => Some(*padre), _ => None } }
    /// `[...n.getElementsByTagName('*')].filter(x => x.localName === tag)`: descendientes en orden de documento.
    pub fn kids(&self, n: usize, tag: &str) -> Vec<usize> {
        let mut out = Vec::new(); let mut pila: Vec<usize> = self.hijos(n).iter().rev().copied().collect();
        while let Some(k) = pila.pop() {
            if let Nodo::Elem { local, hijos, .. } = &self.nodos[k] { if local == tag { out.push(k); } pila.extend(hijos.iter().rev()); }
        }
        out
    }
    /// getAttribute(nombre cualificado)
    pub fn attr(&self, n: usize, q: &str) -> Option<String> { match &self.nodos[n] { Nodo::Elem { attrs, .. } => attrs.iter().find(|a| a.0 == q).map(|a| a.2.clone()), _ => None } }
    /// `[...e.attributes].find(a => a.localName === l)?.value`
    pub fn attr_local(&self, n: usize, l: &str) -> Option<String> { match &self.nodos[n] { Nodo::Elem { attrs, .. } => attrs.iter().find(|a| a.1 == l).map(|a| a.2.clone()), _ => None } }
    /// textContent
    pub fn texto(&self, n: usize) -> String {
        let mut s = String::new(); let mut pila = vec![n];
        while let Some(k) = pila.pop() { match &self.nodos[k] { Nodo::Texto { t, .. } => s.push_str(t), Nodo::Elem { hijos, .. } | Nodo::Doc { hijos } => pila.extend(hijos.iter().rev()) } }
        s
    }
    /// a.contains(b)
    pub fn contiene(&self, a: usize, b: usize) -> bool { let mut k = Some(b); while let Some(x) = k { if x == a { return true; } k = self.padre(x); } false }
}

fn es_char(c: char) -> bool { matches!(c, '\t' | '\n' | '\r' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..='\u{10FFFF}') }
fn ini_nombre(c: char) -> bool { c == ':' || c == '_' || c.is_alphabetic() }
fn sig_nombre(c: char) -> bool { ini_nombre(c) || c.is_alphanumeric() || c == '-' || c == '.' || c == '\u{B7}' || ('\u{300}'..='\u{36F}').contains(&c) || c == '\u{203F}' || c == '\u{2040}' }
fn ws(c: char) -> bool { matches!(c, ' ' | '\t' | '\n' | '\r') }
fn local_de(q: &str) -> String { match q.find(':') { Some(p) => q[p + 1..].to_string(), None => q.to_string() } }

struct L { c: Vec<char>, i: usize }
impl L {
    fn mira(&self, s: &str) -> bool { let mut k = self.i; for ch in s.chars() { if self.c.get(k) != Some(&ch) { return false; } k += 1; } true }
    fn nombre(&mut self) -> Option<String> {
        let a = self.i;
        if !self.c.get(self.i).is_some_and(|&c| ini_nombre(c)) { return None; }
        self.i += 1; while self.c.get(self.i).is_some_and(|&c| sig_nombre(c)) { self.i += 1; }
        Some(self.c[a..self.i].iter().collect())
    }
    fn salta_ws(&mut self) -> bool { let a = self.i; while self.c.get(self.i).is_some_and(|&c| ws(c)) { self.i += 1; } self.i > a }
    /// una referencia &...; (ya en '&'): el carácter, o None si es un error
    fn referencia(&mut self) -> Option<String> {
        self.i += 1;
        if self.c.get(self.i) == Some(&'#') {
            self.i += 1; let hex = self.c.get(self.i) == Some(&'x'); if hex { self.i += 1; }
            let a = self.i; while self.c.get(self.i).is_some_and(|c| if hex { c.is_ascii_hexdigit() } else { c.is_ascii_digit() }) { self.i += 1; }
            if a == self.i || self.c.get(self.i) != Some(&';') { return None; }
            let s: String = self.c[a..self.i].iter().collect(); self.i += 1;
            let v = u32::from_str_radix(&s, if hex { 16 } else { 10 }).ok()?;
            let ch = char::from_u32(v).filter(|&c| es_char(c))?;
            return Some(ch.to_string());
        }
        let n = self.nombre()?;
        if self.c.get(self.i) != Some(&';') { return None; }
        self.i += 1;
        Some(match n.as_str() { "lt" => "<", "gt" => ">", "amp" => "&", "apos" => "'", "quot" => "\"", _ => return None }.to_string())
    }
}

/// Analiza el XML. Nunca falla: con un error, el árbol se queda como estaba y `error` es verdadero.
pub fn parse(t: &str) -> Doc {
    // fin de línea: \r\n y \r sueltos pasan a \n
    let norm: String = t.replace("\r\n", "\n").replace('\r', "\n");
    let mut l = L { c: norm.chars().collect(), i: 0 };
    let mut d = Doc { nodos: vec![Nodo::Doc { hijos: Vec::new() }], error: false };
    let mut pila: Vec<usize> = vec![0];
    let mut ns: Vec<Vec<(String, String)>> = vec![vec![("xml".into(), "http://www.w3.org/XML/1998/namespace".into())]];
    let mut raiz_hecha = false;
    let mal = |d: &mut Doc| { d.error = true; };
    let mut texto = |d: &mut Doc, pila: &[usize], s: &str| {
        if s.is_empty() { return; }
        let p = *pila.last().unwrap();
        if let Some(&u) = d.hijos(p).last() { if let Nodo::Texto { t, .. } = &mut d.nodos[u] { t.push_str(s); return; } }
        d.nodos.push(Nodo::Texto { t: s.to_string(), padre: p }); let id = d.nodos.len() - 1;
        if let Nodo::Doc { hijos } | Nodo::Elem { hijos, .. } = &mut d.nodos[p] { hijos.push(id); }
    };
    if l.mira("<?xml") && l.c.get(5).is_some_and(|&c| ws(c)) {
        match (5..l.c.len()).find(|&k| l.c[k] == '?' && l.c.get(k + 1) == Some(&'>')) { Some(k) => l.i = k + 2, None => { mal(&mut d); return d; } }
    }
    while l.i < l.c.len() {
        let dentro = pila.len() > 1;
        if l.mira("<!--") {
            match (l.i + 4..l.c.len()).find(|&k| l.c[k] == '-' && l.c.get(k + 1) == Some(&'-')) {
                Some(k) if l.c.get(k + 2) == Some(&'>') => l.i = k + 3,
                _ => { mal(&mut d); return d; }
            }
            continue;
        }
        if l.mira("<![CDATA[") {
            if !dentro { mal(&mut d); return d; }
            match (l.i + 9..l.c.len()).find(|&k| l.mira_en(k, "]]>")) {
                Some(k) => { let s: String = l.c[l.i + 9..k].iter().collect(); if !s.chars().all(es_char) { mal(&mut d); return d; } texto(&mut d, &pila, &s); l.i = k + 3; }
                None => { mal(&mut d); return d; }
            }
            continue;
        }
        if l.mira("<!DOCTYPE") {
            if dentro || raiz_hecha { mal(&mut d); return d; }
            let mut prof = 0i32; let mut k = l.i + 9;
            loop { match l.c.get(k) { None => { mal(&mut d); return d; } Some('[') => prof += 1, Some(']') => prof -= 1, Some('>') if prof <= 0 => break, _ => {} } k += 1; }
            l.i = k + 1; continue;
        }
        if l.mira("<?") {
            l.i += 2; let Some(n) = l.nombre() else { mal(&mut d); return d; };
            if n.eq_ignore_ascii_case("xml") { mal(&mut d); return d; }
            match (l.i..l.c.len()).find(|&k| l.c[k] == '?' && l.c.get(k + 1) == Some(&'>')) { Some(k) => l.i = k + 2, None => { mal(&mut d); return d; } }
            continue;
        }
        if l.mira("</") {
            l.i += 2; let Some(n) = l.nombre() else { mal(&mut d); return d; };
            l.salta_ws();
            if l.c.get(l.i) != Some(&'>') { mal(&mut d); return d; }
            l.i += 1;
            let top = *pila.last().unwrap();
            match &d.nodos[top] { Nodo::Elem { qname, .. } if *qname == n => {}, _ => { mal(&mut d); return d; } }
            pila.pop(); ns.pop();
            if pila.len() == 1 { raiz_hecha = true; }
            continue;
        }
        if l.c[l.i] == '<' {
            if raiz_hecha && !dentro { mal(&mut d); return d; }
            l.i += 1;
            let Some(q) = l.nombre() else { mal(&mut d); return d; };
            let mut attrs: Vec<(String, String, String)> = Vec::new();
            let vacio;
            loop {
                let hubo = l.salta_ws();
                match l.c.get(l.i) {
                    Some('>') => { l.i += 1; vacio = false; break; }
                    Some('/') if l.c.get(l.i + 1) == Some(&'>') => { l.i += 2; vacio = true; break; }
                    None => { mal(&mut d); return d; }
                    _ => {}
                }
                if !hubo { mal(&mut d); return d; }
                let Some(an) = l.nombre() else { mal(&mut d); return d; };
                l.salta_ws();
                if l.c.get(l.i) != Some(&'=') { mal(&mut d); return d; }
                l.i += 1; l.salta_ws();
                let comilla = match l.c.get(l.i) { Some(&c) if c == '"' || c == '\'' => c, _ => { mal(&mut d); return d; } };
                l.i += 1;
                let mut v = String::new();
                loop {
                    match l.c.get(l.i) {
                        None => { mal(&mut d); return d; }
                        Some(&c) if c == comilla => { l.i += 1; break; }
                        Some('<') => { mal(&mut d); return d; }
                        Some('&') => { match l.referencia() { Some(s) => v.push_str(&s), None => { mal(&mut d); return d; } } }
                        Some(&c) => { if !es_char(c) { mal(&mut d); return d; } v.push(if ws(c) { ' ' } else { c }); l.i += 1; }
                    }
                }
                if attrs.iter().any(|a| a.0 == an) { mal(&mut d); return d; }
                attrs.push((an.clone(), local_de(&an), v));
            }
            // espacios de nombres
            let mut decl: Vec<(String, String)> = Vec::new();
            for a in &attrs { if a.0 == "xmlns" { decl.push((String::new(), a.2.clone())); } else if let Some(p) = a.0.strip_prefix("xmlns:") { decl.push((p.to_string(), a.2.clone())); } }
            ns.push(decl);
            let ligado = |p: &str, ns: &Vec<Vec<(String, String)>>| ns.iter().rev().any(|s| s.iter().any(|(k, _)| k == p));
            if let Some(pos) = q.find(':') { if !ligado(&q[..pos], &ns) { mal(&mut d); ns.pop(); return d; } }
            for a in &attrs { if a.0.starts_with("xmlns") && (a.0 == "xmlns" || a.0.starts_with("xmlns:")) { continue; } if let Some(pos) = a.0.find(':') { if !ligado(&a.0[..pos], &ns) { mal(&mut d); ns.pop(); return d; } } }
            let p = *pila.last().unwrap();
            d.nodos.push(Nodo::Elem { local: local_de(&q), qname: q, attrs, hijos: Vec::new(), padre: p });
            let id = d.nodos.len() - 1;
            if let Nodo::Doc { hijos } | Nodo::Elem { hijos, .. } = &mut d.nodos[p] { hijos.push(id); }
            if vacio { ns.pop(); if pila.len() == 1 { raiz_hecha = true; } } else { pila.push(id); }
            continue;
        }
        // texto
        let mut s = String::new();
        while l.i < l.c.len() && l.c[l.i] != '<' {
            let c = l.c[l.i];
            if c == '&' {
                if !dentro { mal(&mut d); return d; }
                match l.referencia() { Some(r) => s.push_str(&r), None => { texto(&mut d, &pila, &s); mal(&mut d); return d; } }
                continue;
            }
            if !es_char(c) || (c == ']' && l.mira("]]>")) { if dentro { texto(&mut d, &pila, &s); } mal(&mut d); return d; }
            if !dentro && !ws(c) { mal(&mut d); return d; }
            s.push(c); l.i += 1;
        }
        if dentro { texto(&mut d, &pila, &s); }
    }
    if pila.len() > 1 || !raiz_hecha { d.error = true; }
    d
}
impl L { fn mira_en(&self, k: usize, s: &str) -> bool { let mut j = k; for ch in s.chars() { if self.c.get(j) != Some(&ch) { return false; } j += 1; } true } }
