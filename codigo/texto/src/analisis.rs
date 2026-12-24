//! Lo que dice el documento (docAnalyze de la web): geometría, bloques, orden de lectura, tablas, el papel de cada línea,
//! los datos compartidos (variables), las cuentas de una factura y el tipo de documento. Mismas reglas y mismos umbrales.
//! Los índices de los tramos son de caracteres (la web cuenta en UTF-16; en texto latino es lo mismo).
use crate::ocr::med;
use crate::texto_norm::norm;
use regex::Regex;
use std::sync::LazyLock;

fn re(s: &str) -> Regex { Regex::new(s).unwrap() }
fn med0(v: &[f64], d: f64) -> f64 { let m = med(v); if m == 0.0 || !m.is_finite() { d } else { m } }

/// Una línea ya medida: su texto y su fuente (lo que la web guarda en R.F).
#[derive(Clone, Debug, Default)]
pub struct Entrada { pub text: String, pub fam: String, pub wt: u16, pub size: f64, pub sp: f64, pub x: f64, pub y: f64, pub ang: f64, pub fill: String, pub conf: f64, pub sc: f64, pub w: f64,
    /// la caja leída (R.P: centro, ancho, alto y giro) y el color del fondo que midió la fuente (R.F.bg)
    pub p: [f64; 5], pub bg: String,
    /// cursiva (las líneas de un PDF con su fuente exacta; el OCR no la mide)
    pub it: bool,
    /// nativo: espacio de más entre palabras, en píxeles (texto justificado)
    pub ws: f64,
    /// nativo: escala horizontal de la fuente (1 = tal cual; 0 se toma como 1)
    pub esc: f64 }

#[derive(Clone, Debug)]
pub struct Tramo { pub role: &'static str, pub a: usize, pub b: usize, pub value: String, pub label: Option<String>, pub conf: f64 }
#[derive(Clone, Debug, Default)]
pub struct Celda { pub table: usize, pub col: usize, pub row: usize }

#[derive(Clone, Debug, Default)]
pub struct Linea {
    pub i: usize, pub text: String, pub ch: Vec<char>, pub e: Entrada, pub u0: f64, pub u1: f64, pub v: f64, pub w: f64, pub size: f64, pub top: f64, pub bot: f64,
    pub wt: u16, pub script: bool, pub caps: bool, pub tracking: f64,
    pub block: usize, pub cell: Option<Celda>, pub ents: Vec<Tramo>, pub spans: Vec<Tramo>, pub role: &'static str, pub conf_role: f64,
    pub label: Option<(usize, usize, String)>, pub label_of: Option<usize>, pub labeled_by: Option<usize>, pub value_role: Option<&'static str>,
}
#[derive(Clone, Debug)]
pub struct Bloque { pub id: String, pub lines: Vec<usize>, pub u0: f64, pub u1: f64, pub top: f64, pub bot: f64, pub align: Option<&'static str>, pub lead: Option<f64>, pub kind: &'static str, pub size: f64 }
#[derive(Clone, Debug)]
pub struct Tabla { pub id: String, pub rows: usize, pub cols: usize, pub header: Option<usize>, pub u0: f64, pub u1: f64, pub top: f64, pub bot: f64 }
#[derive(Clone, Debug)]
pub struct Inst { pub line: usize, pub a: usize, pub b: usize, pub case: &'static str, pub role: &'static str, pub label: Option<String>, pub inside: bool }
#[derive(Clone, Debug)]
pub struct Variable { pub name: String, pub role: &'static str, pub value: String, pub inst: Vec<Inst>, pub conf: f64, pub shared: bool }
#[derive(Clone, Debug)]
#[derive(serde::Serialize,serde::Deserialize)]
pub struct Relacion { #[serde(deserialize_with="crate::editable::estado::etiqueta")] pub kind: crate::editable::estado::Etiqueta, pub of: Vec<String>, pub result: String, pub pct: Option<f64>, #[serde(deserialize_with="crate::editable::estado::opcional")] pub round: Option<crate::editable::estado::Etiqueta> }
#[derive(Clone, Debug)]
#[derive(serde::Serialize,serde::Deserialize)]
pub struct Tipo { pub r#type: String, pub confidence: f64, pub evidence: Vec<String>, pub scores: Vec<(String, f64)> }
#[derive(Clone, Debug)]
pub struct Analisis { pub l: Vec<Linea>, pub th: f64, pub b: Vec<Bloque>, pub o: Vec<usize>, pub t: Vec<Tabla>, pub v: Vec<Variable>, pub r: Vec<Relacion>, pub tipo: Tipo }

// ---- utilidades de texto (índices de caracteres)
fn cs(s: &str) -> Vec<char> { s.chars().collect() }
fn sl(c: &[char], a: usize, b: usize) -> String { c[a.min(c.len())..b.min(c.len())].iter().collect() }
fn ci(s: &str, byte: usize) -> usize { s[..byte].chars().count() }
fn index_of(h: &[char], n: &[char], from: usize) -> Option<usize> {
    if n.is_empty() { return Some(from.min(h.len())); }
    if h.len() < n.len() { return None; }
    (from..=h.len() - n.len()).find(|&i| h[i..i + n.len()] == *n)
}
fn nwords(t: &str) -> usize { t.split_whitespace().count().max(1) }
fn trim_end_colon(t: &str) -> String { t.strip_suffix(':').unwrap_or(t).to_string() }
fn has_letter(t: &str) -> bool { t.chars().any(|c| c.is_alphabetic()) }

pub static DOC_SCRIPT: LazyLock<Regex> = LazyLock::new(|| crate::doc::DOC_SCRIPT.clone());
const MES: &str = "(?:enero|febrero|marzo|abril|mayo|junio|julio|agosto|septiembre|setiembre|octubre|noviembre|diciembre|january|february|march|april|may|june|july|august|september|october|november|december)";
const B: &str = "(?-u:\\b)";
static DOC_RX: LazyLock<Vec<(&'static str, Regex)>> = LazyLock::new(|| {
    let b = B;
    vec![
        ("email", re(r"[\p{L}\p{N}._%+-]+@[\p{L}\p{N}.-]+\.[\p{L}]{2,}")),
        ("url", re(&format!(r"{b}(?:https?://|www\.)[\p{{L}}\p{{N}}.\-/_%?=&#]+\.[\p{{L}}]{{2,}}[\p{{L}}\p{{N}}.\-/_%?=&#]*"))),
        ("iban", re(&format!(r"{b}[A-Z]{{2}}[0-9]{{2}}(?:\s?[A-Z0-9]{{4}}){{3,7}}(?:\s?[A-Z0-9]{{1,4}})?"))),
        ("date", re(&format!(r"(?i){b}[0-9]{{1,2}}\s+de\s+{MES}(?:\s+de)?\s+[0-9]{{4}}{b}|{b}{MES}\s+[0-9]{{1,2}},?\s+[0-9]{{4}}{b}|{b}[0-9]{{1,2}}\s+{MES}\s+[0-9]{{4}}{b}|{b}[0-9]{{1,2}}[/.-][0-9]{{1,2}}[/.-][0-9]{{2,4}}{b}|{b}[0-9]{{4}}-[0-9]{{2}}-[0-9]{{2}}{b}"))),
        ("year_range", re(&format!(r"(?i){b}(?:19|20)[0-9]{{2}}\s*[–—-]\s*(?:(?:19|20)[0-9]{{2}}|actualidad|presente|hoy|present){b}"))),
        ("amount", re(&format!(r"(?:[€$£]\s?)?{b}[0-9]{{1,3}}(?:[.\s][0-9]{{3}})*(?:,[0-9]{{2}}){b}(?:\s?(?:€|EUR|USD|\$))?|(?:[€$£]\s?)[0-9]+(?:[.,][0-9]{{2}})?|{b}[0-9]+(?:[.,][0-9]{{2}})\s?(?:€|EUR|USD)"))),
        ("percent", re(&format!(r"{b}[0-9]{{1,3}}(?:[.,][0-9]+)?\s?%"))),
        ("phone", re(&format!(r"(?:\+[0-9]{{1,3}}[\s.-]?)?(?:\([0-9]{{2,4}}\)[\s.-]?)?[0-9]{{2,4}}(?:[\s.-][0-9]{{2,4}}){{1,4}}{b}"))),
        ("tax_id", re(&format!(r"{b}(?:[A-HJ-NP-SUVW][0-9]{{7}}[0-9A-J]|[0-9]{{8}}[A-Z]|[XYZ][0-9]{{7}}[A-Z]|[A-Z&Ñ]{{3,4}}[0-9]{{6}}[A-Z0-9]{{3}}){b}"))),
        ("doc_number", re(&format!(r"{b}(?:19|20)[0-9]{{2}}[-/][0-9]{{2,6}}{b}|{b}[A-Z]{{1,4}}-?[0-9]{{3,8}}{b}"))),
    ]
});
static DOC_LABELS: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| vec![
    (re(r"^(?:nombre(?: completo)?|name|alumno|alumna|participante|titular)$"), "person_name"), (re(r"^(?:cliente|facturar a|bill to|destinatario)$"), "customer"),
    (re(r"^(?:fecha(?: de emisi[oó]n| de factura)?|date|emitida|expedido)$"), "date"), (re(r"^(?:vencimiento|fecha de vencimiento|due(?: date)?|v[aá]lido hasta)$"), "due_date"),
    (re(r"^(?:n[ºo°]\.?(?: de)? factura|factura n[ºo°]?|n[uú]mero(?: de factura)?|invoice(?: no\.?| number| #)?|ref(?:erencia)?\.?|n[ºo°])$"), "doc_number"),
    (re(r"^(?:nif|cif|dni|nie|rfc|cuit|rut|vat|tax id|n\.?i\.?f\.?)$"), "tax_id"), (re(r"^iban$"), "iban"), (re(r"^(?:tel[eé]fono|tel\.?|t\.|m[oó]vil|phone|celular)$"), "phone"),
    (re(r"^(?:e-?mail|correo(?: electr[oó]nico)?|mail)$"), "email"), (re(r"^(?:direcci[oó]n|domicilio|address)$"), "address"), (re(r"^(?:web|sitio web|p[aá]gina web|website)$"), "url"),
    (re(r"^(?:subtotal|base imponible|base)$"), "amount_subtotal"), (re(r"^(?:iva|i\.v\.a\.|impuestos?|tax|vat)(?:\s*\(\s*[0-9]+(?:[.,][0-9]+)?\s*%\s*\))?$"), "amount_tax"), (re(r"^(?:total(?: a pagar| factura)?|importe total)$"), "amount_total"),
    (re(r"^(?:empresa|compa[ñn][ií]a|company|organizaci[oó]n)$"), "organization"), (re(r"^(?:cargo|puesto|position|title)$"), "job_title"), (re(r"^(?:asunto|subject|ref\.?)$"), "subject"),
    (re(r"^(?:forma de pago|m[eé]todo de pago|payment)$"), "payment_method"), (re(r"^(?:idiomas?|habilidades|skills)$"), "list"),
]);
static DOC_JOBS: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"(?i){B}(?:director|directora|gerente|consultor|consultora|arquitect[oa]|diseñador[a]?|abogad[oa]|ingenier[oa]|jef[ea]|traductor[a]?|analista|coordinador[a]?|contable|productor[a]?|desarrollador[a]?|programador[a]?|técnic[oa]|tecnic[oa]|responsable|asistente|secretari[oa]|administrativ[oa]|comercial|vendedor[a]?|enfermer[oa]|médic[oa]|profesor[a]?|maestr[oa]|investigador[a]?|fotógraf[oa]|redactor[a]?|periodista|economista|auditor[a]?|especialista|supervisor[a]?|presidente|presidenta|ceo|cto|cfo|manager|engineer|designer|developer|consultant|analyst|director|assistant|officer|lead|head of){B}")));
static DOC_ORG: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"{B}(?:S\.?L\.?U?\.?|S\.?A\.?(?:\s?de\s?C\.?V\.?)?|S\.?A\.?S\.?|Inc\.?|Ltd\.?|LLC|GmbH|S\.?C\.?|& Co\.?|Grupo|Estudio|Studio|Lab|Labs|Digital|Diseño|Ingeniería|Legal|Consultores|Consulting|Abogados|Asociados|Universidad|Instituto|Academia|Fundación|Colegio|Escuela|Hospital|Clínica|Banco|Agencia|Taller|Editorial|Ediciones|Servicios|Soluciones|Group|Company|Corp\.?|Departamento|Área|Area|Equipo|Recursos Humanos|Comité|Ayuntamiento|Ministerio|Asociación|Sociedad|Cooperativa|Consejo|Oficina|Dirección General|Department|Team|Office){B}")));
static DOC_ORG_SUFFIX: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"(?:{B}(?:S\.?L\.?U?|S\.?A\.?(?:\s?de\s?C\.?V\.?)?|S\.?A\.?S|Inc|Ltd|LLC|GmbH|Corp)\.?\s*$)|^Grupo\s+\p{{Lu}}")));
static DOC_SAL: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^(?:estimad[oa]s?|querid[oa]s?|apreciad[oa]s?|distinguid[oa]s?|muy señor|señor(?:a|es)?|sr\.|sra\.|dear|hola|a quien corresponda|to whom)"));
static DOC_CLOSE: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^(?:atentamente|cordialmente|un (?:cordial )?saludo|saludos(?: cordiales)?|reciba un saludo|sinceramente|sincerely|best regards|kind regards|regards|gracias)[,.]?$"));
static DOC_HEADWORDS: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^(?:perfil(?: profesional)?|experiencia(?: profesional| laboral)?|formaci[oó]n(?: acad[eé]mica)?|educaci[oó]n|estudios|habilidades|competencias|idiomas|contacto|referencias|intereses|aptitudes|proyectos|certificaciones|logros|resumen|sobre m[ií]|datos personales|skills|experience|education|languages|contact|profile|summary|factura|invoice|presupuesto|certificado|diploma|constancia|contrato|recibo|albar[aá]n)$"));
static TITLE: LazyLock<Regex> = LazyLock::new(|| re(r"^[\p{Lu}][\p{Ll}'’.-]+$"));
static DOC_PART: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^(?:de|del|la|las|los|y|e|da|do|dos|van|von|di|le)$"));
const FIRST: &str = "aaron abel abril adam adela adolfo adrian adriana agustin agustina aitana aitor alan alba albert alberto alejandra alejandro alex alexandra alexis alfonso alfredo alice alicia alma alonso alvaro amaia amanda amelia amy ana andrea andres andrew angel angela angeles anibal anna anne anthony antonia antonio araceli ariadna ariel arnau arthur arturo aurora barbara beatriz belen ben benjamin bernardo betty bianca blanca borja brian bruno camila candela carina carla carlos carlota carmen carol carolina catalina catherine cecilia celia cesar charles charlotte chris christian christopher clara claudia claudio concepcion consuelo cristian cristina cristobal dalia damian daniel daniela dario david debora deborah diana diego dolores domingo donald dorothy dulce eduardo edward elena eliana elias elisa elizabeth eloisa elsa elvira emilia emiliano emilio emily emma enrique eric ernesto esperanza esteban estefania estela ester esther ethan eugenia eugenio eva fabian fabio fabiola federico felipe felix fernanda fernando fidel flor florencia francisca francisco frank gabriel gabriela gael gema george gerardo german gilberto gisela gloria goncalo gonzalo grace graciela gregorio guadalupe guillermo gustavo hannah harry hector helen helena henry hernan hilda hugo ignacio ines irene isaac isabel isidro ismael ivan jack jacob jaime james jane jason javier jazmin jennifer jessica jesus jimena joana joao joaquin john jordi jorge jose josefa josefina joseph joshua juan juana julia julian juliana julio karen karina kate kevin laia lara larissa laura leire leonardo leonor leticia liam lidia liliana linda lisa lola lorena lorenzo lourdes lucas lucia luciana luciano lucio lucy luis luisa luz macarena manuel manuela marc marcela marcelo marco marcos margaret margarita maria mariana mariano marina mario marisol mark marta martin martina mary mateo matias matthew maximiliano mercedes michael michelle miguel milagros miriam moises monica murilo nadia nancy natalia nerea nicholas nicolas noah noelia norma nuria octavio olga oliver olivia omar oriol oscar pablo paloma pamela patricia patricio patrick paul paula paulina pedro peter pilar rachel rafael rafaela ramiro ramon raquel raul rebeca rebecca regina renata ricardo richard robert roberto rocio rodrigo rogelio rosa rosario ruben ruth ryan salvador samantha samuel sandra santiago sara sarah scott sebastian sergio silvia simon sofia sonia sophia steven susan susana teresa thiago thomas tiago timothy tomas valentin valentina valeria vanesa veronica vicente victor victoria violeta virginia vitor william xavier ximena yolanda zoe";
static DOC_FIRST: LazyLock<std::collections::HashSet<&'static str>> = LazyLock::new(|| FIRST.split(' ').collect());
pub fn first_name(t: &str) -> bool { DOC_FIRST.contains(norm(t.split_whitespace().next().unwrap_or("")).as_str()) }
pub fn looks_name(t: &str) -> bool {
    let ws: Vec<&str> = t.split_whitespace().collect(); if ws.len() < 2 || ws.len() > 5 { return false; }
    if !TITLE.is_match(ws[0]) || !TITLE.is_match(ws[ws.len() - 1]) { return false; }
    ws.iter().all(|w| TITLE.is_match(w) || DOC_PART.is_match(w)) && !t.chars().any(|c| c.is_ascii_digit()) && !DOC_ORG.is_match(t) && !DOC_JOBS.is_match(t) && !DOC_HEADWORDS.is_match(t)
}
static RE_JOBRUN: LazyLock<Regex> = LazyLock::new(|| re(r"\p{Lu}[\p{Ll}'’-]+(?:\s+(?:(?:de|del|y|e|of|and)\s+)?\p{Lu}[\p{Ll}'’-]+){0,4}"));
static RE_CUE: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"(?i)(?:puesto|cargo|plaza|vacante|posici[oó]n|position|role)\s+(?:de|of)\s+$|{B}como\s+$|{B}as\s+(?:an?\s+)?$")));
pub fn job_runs(t: &str) -> Vec<(usize, usize, f64)> {
    let c = cs(t); let mut out = Vec::new();
    for m in RE_JOBRUN.find_iter(t) {
        let v = m.as_str(); let a = ci(t, m.start()); let b = ci(t, m.end()); let pre = sl(&c, a.saturating_sub(24), a);
        let cue = RE_CUE.is_match(&pre); let job = DOC_JOBS.is_match(v);
        if !(cue || job) || (a == 0 && !cue && sl(&c, b, c.len()).trim().is_empty()) { continue; }
        if first_name(v) || DOC_HEADWORDS.is_match(v) { continue; }
        out.push((a, b, if cue && job { 0.92 } else if cue { 0.8 } else { 0.75 }));
    }
    out
}
pub fn entities(t: &str) -> Vec<Tramo> {
    let c = cs(t); let mut taken = vec![false; c.len() + 1]; let mut out: Vec<Tramo> = Vec::new();
    for (role, rx) in DOC_RX.iter() {
        for m in rx.find_iter(t) {
            let a = ci(t, m.start()); let mut b = ci(t, m.end()); let v = m.as_str();
            if *role == "phone" { let dg = v.chars().filter(|c| c.is_ascii_digit()).count(); if dg < 7 || dg > 15 || RE_YY.is_match(v.trim()) { continue; } }
            if *role == "doc_number" && !RE_3D.is_match(v) { continue; }
            while b > a && c[b - 1].is_whitespace() { b -= 1; }
            if b <= a || (a..b).any(|i| taken[i]) { continue; }
            for i in a..b { taken[i] = true; }
            out.push(Tramo { role, a, b, value: sl(&c, a, b), label: None, conf: 0.0 });
        }
    }
    out.sort_by_key(|q| q.a); out
}
static RE_YY: LazyLock<Regex> = LazyLock::new(|| re(r"^[0-9]{4}\s*[–-]\s*[0-9]{4}$"));
static RE_3D: LazyLock<Regex> = LazyLock::new(|| re(r"[0-9]{3}"));

fn rgb_of(h: &str) -> [f64; 3] { if h.len() < 7 { return [0.0; 3]; } [1, 3, 5].map(|i| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0) as f64) }
fn cdist(p: [f64; 3], q: [f64; 3]) -> f64 { (p[0] - q[0]).abs().max((p[1] - q[1]).abs()).max((p[2] - q[2]).abs()) }

// ---- geometría
pub fn geom(rows: &[Entrada]) -> (Vec<Linea>, f64) {
    let th = med(&rows.iter().map(|e| e.ang).collect::<Vec<_>>()); let (c, s) = (th.cos(), th.sin());
    let l = rows.iter().enumerate().map(|(i, e)| {
        let u0 = c * e.x + s * e.y; let v = -s * e.x + c * e.y; let au = (e.ang - th).cos();
        Linea { i, text: e.text.clone(), ch: cs(&e.text), u0, u1: u0 + e.w * au, v, w: e.w, size: e.size, top: v - 0.74 * e.size, bot: v + 0.22 * e.size, wt: e.wt,
            script: DOC_SCRIPT.is_match(&e.fam), caps: has_letter(&e.text) && e.text == e.text.to_uppercase(), tracking: e.sp / e.size.max(1.0), e: e.clone(), role: "", ..Default::default() }
    }).collect();
    (l, th)
}
static RE_COLON_END: LazyLock<Regex> = LazyLock::new(|| re(r"[:]$"));
static RE_LL_END: LazyLock<Regex> = LazyLock::new(|| re(r"[\p{Ll},]$"));
static RE_SP_LL: LazyLock<Regex> = LazyLock::new(|| re(r"\s\p{Ll}"));
fn fcmp(a: f64, b: f64) -> std::cmp::Ordering { a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal) }

pub fn blocks(l: &mut [Linea]) -> Vec<Bloque> {
    let mut ord: Vec<usize> = (0..l.len()).collect(); ord.sort_by(|&a, &b| fcmp(l[a].v, l[b].v).then(fcmp(l[a].u0, l[b].u0)));
    let mut par: Vec<usize> = (0..ord.len()).collect();
    fn find(p: &mut [usize], i: usize) -> usize { if p[i] == i { i } else { let r = find(p, p[i]); p[i] = r; r } }
    let same = |a: &Linea, b: &Linea| (a.size / b.size - 1.0).abs() < 0.12 && cdist(rgb_of(&a.e.fill), rgb_of(&b.e.fill)) < 60.0 && a.script == b.script && (a.wt as i32 - b.wt as i32).abs() <= 200 && a.caps == b.caps;
    for i in 0..ord.len() {
        let a = &l[ord[i]]; let mut best: Option<(usize, f64)> = None;
        for j in i + 1..ord.len() {
            let b = &l[ord[j]]; let dv = b.v - a.v; if dv <= 0.5 * a.size { continue; } if dv > 2.0 * a.size.max(b.size) { break; }
            let ov = a.u1.min(b.u1) - a.u0.max(b.u0); let tol = 0.6 * a.size.min(b.size);
            let aligned = (a.u0 - b.u0).abs() < tol || (a.u1 - b.u1).abs() < tol || ((a.u0 + a.u1) / 2.0 - (b.u0 + b.u1) / 2.0).abs() < tol;
            if ov > 0.0 && aligned && same(a, b) && best.map_or(true, |x| dv < x.1) { best = Some((j, dv)); }
        }
        if let Some((j, _)) = best { let ri = find(&mut par, i); let rj = find(&mut par, j); par[ri] = rj; }
    }
    let mut groups: Vec<(usize, Vec<usize>)> = Vec::new();
    for i in 0..ord.len() { let r = find(&mut par, i); match groups.iter_mut().find(|g| g.0 == r) { Some(g) => g.1.push(ord[i]), None => groups.push((r, vec![ord[i]])) } }
    let mut out = Vec::new();
    for (id, (_, mut ls)) in groups.into_iter().enumerate() {
        ls.sort_by(|&a, &b| fcmp(l[a].v, l[b].v));
        let g = |f: &dyn Fn(&Linea) -> f64| ls.iter().map(|&k| f(&l[k])).collect::<Vec<f64>>();
        let u0 = g(&|x| x.u0).into_iter().fold(f64::INFINITY, f64::min); let u1 = g(&|x| x.u1).into_iter().fold(f64::NEG_INFINITY, f64::max);
        let top = g(&|x| x.top).into_iter().fold(f64::INFINITY, f64::min); let bot = g(&|x| x.bot).into_iter().fold(f64::NEG_INFINITY, f64::max);
        let f0 = &l[ls[0]];
        let al = if ls.len() < 2 { None } else if ls.iter().all(|&k| (l[k].u0 - f0.u0).abs() < 0.6 * l[k].size) { Some("left") } else if ls.iter().all(|&k| (l[k].u1 - f0.u1).abs() < 0.6 * l[k].size) { Some("right") }
            else if ls.iter().all(|&k| ((l[k].u0 + l[k].u1) / 2.0 - (f0.u0 + f0.u1) / 2.0).abs() < 0.6 * l[k].size) { Some("center") } else { None };
        let lead = if ls.len() > 1 { Some(med(&(1..ls.len()).map(|i| (l[ls[i]].v - l[ls[i - 1]].v) / l[ls[i]].size).collect::<Vec<_>>())) } else { None };
        let wmax = g(&|x| x.u1 - x.u0).into_iter().fold(f64::NEG_INFINITY, f64::max);
        let head = &ls[..ls.len() - 1];
        let full = head.iter().filter(|&&k| l[k].u1 - l[k].u0 > 0.72 * wmax).count();
        let para = ls.len() >= 2 && al == Some("left") && full + (ls.len() - 1) / 4 >= ls.len() - 1 && !head.iter().any(|&k| RE_COLON_END.is_match(&l[k].text))
            && head.iter().any(|&k| RE_LL_END.is_match(&l[k].text) || RE_SP_LL.is_match(&l[k].text));
        let kind = if para { "paragraph" } else if ls.len() > 1 { "list" } else { "line" };
        let size = med(&g(&|x| x.size));
        for &k in &ls { l[k].block = out.len(); }
        out.push(Bloque { id: format!("b{}", id + 1), lines: ls, u0, u1, top, bot, align: al, lead, kind, size });
    }
    out
}
pub fn order(bl: &[Bloque]) -> Vec<usize> {
    fn cut(bl: &[Bloque], bs: Vec<usize>) -> Vec<usize> {
        if bs.len() <= 1 { return bs; }
        let mut by = bs.clone(); by.sort_by(|&a, &b| fcmp(bl[a].top, bl[b].top));
        let mut reach = bl[by[0]].bot; let mut best: Option<(usize, f64)> = None;
        for i in 1..by.len() { let g = bl[by[i]].top - reach; if g > 0.0 && best.map_or(true, |x| g > x.1) { best = Some((i, g)); } reach = reach.max(bl[by[i]].bot); }
        let mut bx = bs.clone(); bx.sort_by(|&a, &b| fcmp(bl[a].u0, bl[b].u0));
        let mut rx = bl[bx[0]].u1; let mut bestx: Option<(usize, f64)> = None;
        for i in 1..bx.len() { let g = bl[bx[i]].u0 - rx; if g > 0.0 && bestx.map_or(true, |x| g > x.1) { bestx = Some((i, g)); } rx = rx.max(bl[bx[i]].u1); }
        let sz = med0(&bs.iter().map(|&b| bl[b].size).collect::<Vec<_>>(), 12.0);
        let split = |v: &Vec<usize>, i: usize| { let mut o = cut(bl, v[..i].to_vec()); o.extend(cut(bl, v[i..].to_vec())); o };
        if let Some((i, g)) = bestx { if g > 1.2 * sz && best.map_or(true, |b| g / sz > 2.0 * b.1 / sz) { return split(&bx, i); } }
        if let Some((i, _)) = best { return split(&by, i); }
        if let Some((i, _)) = bestx { return split(&bx, i); }
        by
    }
    cut(bl, (0..bl.len()).collect())
}
static RE_NUMCELL: LazyLock<Regex> = LazyLock::new(|| re(r"^[\s0-9.,€$%()+\-–]+(?:€|EUR|USD|\$)?$"));
pub fn tables(l: &mut [Linea]) -> Vec<Tabla> {
    let mut ord: Vec<usize> = (0..l.len()).collect(); ord.sort_by(|&a, &b| fcmp(l[a].v, l[b].v));
    struct Fila { v: f64, size: f64, cells: Vec<usize> }
    let mut rows: Vec<Fila> = Vec::new();
    for &k in &ord {
        let x = &l[k];
        match rows.iter_mut().find(|r| (r.v - x.v).abs() < 0.45 * r.size.min(x.size)) {
            Some(r) => { r.cells.push(k); r.v = med(&r.cells.iter().map(|&c| l[c].v).collect::<Vec<_>>()); }
            None => rows.push(Fila { v: x.v, size: x.size, cells: vec![k] }),
        }
    }
    for r in rows.iter_mut() { r.cells.sort_by(|&a, &b| fcmp(l[a].u0, l[b].u0)); }
    let mut multi: Vec<&Fila> = rows.iter().filter(|r| r.cells.len() >= 2).collect(); multi.sort_by(|a, b| fcmp(a.v, b.v));
    let edges = |r: &Fila| r.cells.iter().flat_map(|&c| [l[c].u0, l[c].u1]).collect::<Vec<f64>>();
    let matchn = |a: &Fila, b: &Fila| { let sz = a.size.min(b.size); let ea = edges(a); edges(b).iter().filter(|&&x| ea.iter().any(|&y| (x - y).abs() < 0.8 * sz)).count() };
    let mut t: Vec<Vec<&Fila>> = Vec::new(); let mut cur: Option<Vec<&Fila>> = None;
    for r in multi {
        if let Some(c) = cur.as_mut() { let last = *c.last().unwrap(); let dv = r.v - last.v;
            if dv < 4.5 * r.size.max(last.size) && matchn(last, r) >= 2 && (r.cells.len() as i64 - last.cells.len() as i64).abs() <= 2 { c.push(r); continue; } }
        if let Some(c) = cur.take() { if c.len() >= 2 { t.push(c); } }
        cur = Some(vec![r]);
    }
    if let Some(c) = cur.take() { if c.len() >= 2 { t.push(c); } }
    let t: Vec<Vec<&Fila>> = t.into_iter().filter(|t| t.iter().map(|r| r.cells.len()).sum::<usize>() >= 5).collect();
    let mut out = Vec::new(); let mut asg: Vec<(usize, Celda)> = Vec::new();
    for (ti, tb) in t.iter().enumerate() {
        let sz = med(&tb.iter().flat_map(|r| r.cells.iter().map(|&c| l[c].size)).collect::<Vec<_>>());
        struct Col { x: f64, num: bool, cells: Vec<usize> }
        let mut cols: Vec<Col> = Vec::new();
        for r in tb { for &c in &r.cells { let tx = &l[c].text; let num = RE_NUMCELL.is_match(tx) || tx.starts_with(|ch: char| ch.is_ascii_digit()); let x = if num { l[c].u1 } else { l[c].u0 };
            match cols.iter_mut().find(|k| k.num == num && (k.x - x).abs() < 1.2 * sz) { Some(k) => k.cells.push(c), None => cols.push(Col { x, num, cells: vec![c] }) } } }
        cols.sort_by(|a, b| fcmp(a.x, b.x));
        let mut cell: Vec<(usize, usize)> = Vec::new();
        for (i, k) in cols.iter().enumerate() { for &c in &k.cells { cell.push((c, i)); } }
        for (ri, r) in tb.iter().enumerate() { for &c in &r.cells { if let Some(&(_, col)) = cell.iter().rev().find(|x| x.0 == c) { asg.push((c, Celda { table: ti, col, row: ri })); } } }
        let all: Vec<usize> = tb.iter().flat_map(|r| r.cells.iter().copied()).collect();
        out.push(Tabla { id: format!("t{}", ti + 1), rows: tb.len(), cols: cols.len(), header: if tb[0].cells.iter().all(|&c| !l[c].text.chars().any(|ch| ch.is_ascii_digit())) { Some(0) } else { None },
            u0: all.iter().map(|&c| l[c].u0).fold(f64::INFINITY, f64::min), u1: all.iter().map(|&c| l[c].u1).fold(f64::NEG_INFINITY, f64::max),
            top: all.iter().map(|&c| l[c].top).fold(f64::INFINITY, f64::min), bot: all.iter().map(|&c| l[c].bot).fold(f64::NEG_INFINITY, f64::max) });
    }
    for (c, x) in asg { l[c].cell = Some(x); }
    out
}

// ---- papeles
static RE_LAB: LazyLock<Regex> = LazyLock::new(|| re(r"^([\p{L}º°.\s/()%0-9-]{2,32}?)\s*:\s*(.+)$"));
static RE_HTTP: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^https?$"));
static RE_PAREN_END: LazyLock<Regex> = LazyLock::new(|| re(r"\s*\(.*\)\s*$"));
static RE_COURSE: LazyLock<Regex> = LazyLock::new(|| re(r#"(?i)(?:curso|programa|taller|seminario|m[aá]ster|diplomado|m[oó]dulo|course|program|workshop|training)\s+(?:de\s+|en\s+|of\s+)?[«“"‘']([^»”"’']{3,80})[»”"’']"#));
static RE_SUBJ: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)^(?:asunto|subject|ref\.?|re)\s*:"));
static RE_PUNCT_END: LazyLock<Regex> = LazyLock::new(|| re(r"[.:,;]$"));
static RE_PC_END: LazyLock<Regex> = LazyLock::new(|| re(r"[.:]$"));
static RE_ORG_TAIL: LazyLock<Regex> = LazyLock::new(|| re(r"(S\.?L\.?U?|S\.?A|Inc|Ltd|Co)\.$"));
static RE_ADDR: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"(?i)^(?:av(?:enida|\.)?|calle|c/|paseo|plaza|pza\.|camino|carretera|ctra\.|ronda|traves[ií]a|blvd|boulevard|avenue|street|st\.|road|rd\.|carrer|rúa|rua){B}")));
static RE_5D: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"{B}[0-9]{{5}}{B}")));
static RE_PARA_START: LazyLock<Regex> = LazyLock::new(|| re(r#"^[\p{Lu}¿¡«"]"#));
static RE_PARA_END: LazyLock<Regex> = LazyLock::new(|| re(r"[.!?…]$"));
static RE_QTY: LazyLock<Regex> = LazyLock::new(|| re(r"^[0-9]+(?:[.,][0-9]+)?$"));
static RE_ROLES_JR: LazyLock<Regex> = LazyLock::new(|| re(r"^(?:subject|label_value|paragraph|text|mixed|salutation)$"));
static RE_OPEN_PAREN_END: LazyLock<Regex> = LazyLock::new(|| re(r"\(\s*$"));
static RE_CLOSE_PAREN_START: LazyLock<Regex> = LazyLock::new(|| re(r"^\s*\)"));
fn lab_hit(key: &str) -> Option<&'static str> { DOC_LABELS.iter().find(|(r, _)| r.is_match(key)).map(|x| x.1) }
fn whole(role: &'static str, l: &Linea, conf: f64) -> Tramo { Tramo { role, a: 0, b: l.ch.len(), value: l.text.clone(), label: None, conf } }

pub fn roles(l: &mut [Linea], bl: &[Bloque]) {
    let body = med0(&l.iter().map(|x| x.size).collect::<Vec<_>>(), 12.0); let max_sz = l.iter().map(|x| x.size).fold(f64::NEG_INFINITY, f64::max);
    let mut by_v: Vec<usize> = (0..l.len()).collect(); by_v.sort_by(|&a, &b| fcmp(l[a].v, l[b].v));
    for x in l.iter_mut() {
        x.ents = entities(&x.text); x.spans = Vec::new(); x.role = ""; x.conf_role = 0.0;
        let t = x.text.trim().to_string();
        if let Some(m) = RE_LAB.captures(&t) {
            let (g1, g2) = (m.get(1).unwrap().as_str(), m.get(2).unwrap().as_str());
            if !RE_HTTP.is_match(g1.trim()) {
                let key = RE_PAREN_END.replace(&norm(g1), "").to_string(); let hit = lab_hit(&key);
                let g2c = cs(g2); let a = index_of(&x.ch, &g2c, g1.chars().count()).map(|v| v as i64).unwrap_or(-1); let b = a + g2c.len() as i64;
                let colon = x.ch.iter().position(|&c| c == ':').map(|p| p + 1).unwrap_or(0);
                x.label = Some((0, colon, g1.trim().to_string()));
                let e = x.ents.iter().find(|q| q.a as i64 >= a - 1 && q.b as i64 <= b + 1).cloned();
                let role: &'static str = hit.unwrap_or_else(|| e.as_ref().map(|e| e.role).unwrap_or("value"));
                let use_e = e.as_ref().map_or(false, |e| role == e.role || hit.is_none());
                let (sa, sb, val) = if use_e { let e = e.as_ref().unwrap(); (e.a, e.b, e.value.clone()) } else { (a.max(0) as usize, b.max(0) as usize, g2.to_string()) };
                x.spans.push(Tramo { role, a: sa, b: sb, value: val, label: Some(g1.trim().to_string()), conf: if hit.is_some() { 0.97 } else if e.is_some() { 0.9 } else { 0.75 } });
                x.role = "label_value"; x.conf_role = if hit.is_some() { 0.95 } else { 0.8 };
            }
        }
        if let Some(m) = RE_COURSE.captures(&x.text) {
            let g = m.get(1).unwrap(); let st = ci(&x.text, m.get(0).unwrap().start()); let gc = cs(g.as_str());
            if let Some(a) = index_of(&x.ch, &gc, st) { let b = a + gc.len(); if !x.spans.iter().any(|q| q.a < b && a < q.b) { x.spans.push(Tramo { role: "course", a, b, value: g.as_str().to_string(), label: None, conf: 0.9 }); } }
        }
        let ents = x.ents.clone();
        for e in ents { if !x.spans.iter().any(|s| s.a < e.b && e.a < s.b) { x.spans.push(Tramo { conf: 0.93, ..e }); } }
        x.spans.sort_by_key(|s| s.a);
    }
    // etiquetas solas
    for i in 0..l.len() {
        let t = l[i].text.trim().to_string(); let key = norm(&trim_end_colon(&t)); let hit = lab_hit(&key);
        if hit.is_some() && !l[i].spans.is_empty() && l[i].spans.iter().all(|q| q.role == "percent" && RE_OPEN_PAREN_END.is_match(&sl(&l[i].ch, 0, q.a)) && RE_CLOSE_PAREN_START.is_match(&sl(&l[i].ch, q.b, l[i].ch.len()))) { l[i].spans.clear(); }
        let Some(hit) = hit else { continue }; if !l[i].spans.is_empty() { continue; }
        let (lv, lsz, lu0, lu1) = (l[i].v, l[i].size, l[i].u0, l[i].u1);
        let mut right: Vec<usize> = (0..l.len()).filter(|&q| q != i && (l[q].v - lv).abs() < 0.45 * lsz && l[q].u0 > lu1).collect(); right.sort_by(|&a, &b| fcmp(l[a].u0, l[b].u0));
        if let Some(&r) = right.first() { if l[r].u0 - lu1 < 25.0 * lsz { l[i].role = "label"; l[i].label_of = Some(r); l[r].labeled_by = Some(i); l[r].value_role = Some(hit); continue; } }
        if t.ends_with(':') || l[i].caps || l[i].wt >= 600 {
            if let Some(&b) = by_v.iter().find(|&&q| l[q].v > lv + 0.5 * lsz && l[q].v - lv < 2.6 * lsz.max(l[q].size) && (l[q].u0 - lu0).abs() < 0.8 * lsz) { l[i].role = "label"; l[i].label_of = Some(b); l[b].labeled_by = Some(i); l[b].value_role = Some(hit); }
        }
    }
    for i in 0..l.len() {
        if l[i].role == "label" || l[i].role == "label_value" { continue; }
        let t = l[i].text.trim().to_string();
        if let Some(vr0) = l[i].value_role {
            let vr = if vr0 == "customer" { if looks_name(&t) && (first_name(&t) || !DOC_ORG.is_match(&t)) { "person_name" } else { "organization" } } else { vr0 };
            let e = l[i].ents.iter().find(|q| q.role == vr || (vr.starts_with("amount") && q.role == "amount") || (vr == "due_date" && q.role == "date")).cloned();
            let lab = trim_end_colon(&l[l[i].labeled_by.unwrap()].text);
            let x = &mut l[i];
            x.spans = vec![Tramo { role: vr, a: e.as_ref().map_or(0, |e| e.a), b: e.as_ref().map_or(x.ch.len(), |e| e.b), value: e.as_ref().map_or(x.text.clone(), |e| e.value.clone()), label: Some(lab), conf: 0.95 }];
            x.role = "value"; x.conf_role = 0.95; continue;
        }
        let x = &mut l[i];
        if x.script { x.role = "signature"; x.conf_role = 0.85; continue; }
        if DOC_SAL.is_match(&t) && (t.ends_with(':') || t.ends_with(',')) { x.role = "salutation"; x.conf_role = 0.95; continue; }
        if DOC_CLOSE.is_match(&t) { x.role = "closing"; x.conf_role = 0.95; continue; }
        if RE_SUBJ.is_match(&t) { x.role = "subject"; x.conf_role = 0.95; continue; }
        let words = nwords(&t); let tnp = RE_PC_END.replace(&t, "").to_string();
        let para_block = bl[x.block].kind == "paragraph";
        if para_block { x.role = "paragraph"; x.conf_role = 0.9; }
        else if DOC_JOBS.is_match(&t) && words <= 5 && !RE_PUNCT_END.is_match(&t) && x.spans.is_empty() && !DOC_HEADWORDS.is_match(&tnp) && !DOC_ORG.is_match(&t) { x.role = "job_title"; x.conf_role = 0.85; x.spans = vec![whole("job_title", x, 0.85)]; }
        else if DOC_ORG_SUFFIX.is_match(&t) && words <= 6 && !DOC_HEADWORDS.is_match(&tnp) { x.role = "organization"; x.conf_role = 0.92; x.spans = vec![whole("organization", x, 0.92)]; }
        else if DOC_HEADWORDS.is_match(&tnp) || (words <= 5 && x.spans.is_empty() && (x.size >= 1.3 * body || ((x.caps && x.tracking > 0.04) || (x.wt >= 600 && x.size >= 1.1 * body))) && !looks_name(&t)) { x.role = "heading"; x.conf_role = if DOC_HEADWORDS.is_match(&t) { 0.95 } else { 0.75 }; }
        else if x.spans.len() == 1 && x.spans[0].a == 0 && x.spans[0].b + 1 >= x.text.trim().chars().count() { x.role = "value"; x.conf_role = 0.9; }
        else if x.cell.is_some() && x.spans.is_empty() { x.role = "text"; x.conf_role = 0.7; }
        else if looks_name(&t) { x.role = "name?"; x.conf_role = 0.6; }
        else if DOC_JOBS.is_match(&t) && words <= 6 && !RE_PC_END.is_match(&t) { x.role = "job_title"; x.conf_role = 0.8; x.spans = vec![whole("job_title", x, 0.8)]; }
        else if DOC_ORG.is_match(&t) && words <= 6 && !RE_ORG_TAIL.replace(&t, "").ends_with('.') { x.role = "organization"; x.conf_role = 0.85; x.spans = vec![whole("organization", x, 0.85)]; }
        else if RE_ADDR.is_match(&t) || (RE_5D.is_match(&t) && t.contains(',') && !x.spans.iter().any(|s| s.role == "amount")) { x.role = "address"; x.conf_role = 0.85; x.spans = vec![whole("address", x, 0.85)]; }
        else if words >= 6 && RE_PARA_START.is_match(&t) && RE_PARA_END.is_match(&t) && RE_SP_LL.is_match(&t) { x.role = "paragraph"; x.conf_role = 0.8; }
        else { x.role = if x.spans.is_empty() { "text" } else { "mixed" }; x.conf_role = 0.6; }
    }
    // nombres
    let names: Vec<usize> = (0..l.len()).filter(|&i| l[i].role == "name?").collect();
    for i in names {
        let (lv, lsz, lu0, lc) = (l[i].v, l[i].size, l[i].u0, (l[i].u0 + l[i].u1) / 2.0);
        let below = by_v.iter().copied().find(|&q| { let x = &l[q]; (x.v > lv && x.v - lv < 2.8 * lsz.max(x.size) && (x.u0 - lu0).abs() < 2.0 * lsz) || (((x.u0 + x.u1) / 2.0 - lc).abs() < lsz && x.v > lv && x.v - lv < 2.8 * lsz) });
        let near_sig = l.iter().any(|q| q.role == "signature" && (q.v - lv).abs() < 4.0 * lsz) || l.iter().any(|q| q.role == "closing" && lv > q.v && lv - q.v < 8.0 * lsz);
        let top = lsz >= 0.9 * max_sz || lsz >= 1.6 * body;
        let job_below = below.map_or(false, |b| l[b].role == "job_title" || DOC_JOBS.is_match(&l[b].text));
        let in_addr = below.map_or(false, |b| l[b].role == "address" || l[b].role == "organization") && !job_below;
        let first = first_name(&l[i].text);
        let (role, cr) = if first { ("person_name", if top || job_below || near_sig { 0.95 } else { 0.88 }) }
            else if top || near_sig || job_below || l[i].labeled_by.is_some() { ("person_name", if top || job_below { 0.85 } else { 0.75 }) }
            else if in_addr && (0..l.len()).any(|q| q != i && (l[q].role == "name?" || l[q].role == "person_name") && first_name(&l[q].text) && (l[q].v - lv).abs() < 4.0 * lsz) { ("organization", 0.8) }
            else if in_addr { ("person_name", 0.6) } else { ("organization", 0.7) };
        l[i].role = role; l[i].conf_role = cr; l[i].spans = vec![whole(role, &l[i], cr)];
    }
    // el cargo debajo del nombre de la cabecera
    for i in 0..l.len() {
        if !(l[i].role == "person_name" && l[i].size >= 0.9 * max_sz) { continue; }
        let (lv, lsz, lu0, lc) = (l[i].v, l[i].size, l[i].u0, (l[i].u0 + l[i].u1) / 2.0);
        if let Some(b) = by_v.iter().copied().find(|&q| l[q].v > lv && l[q].v - lv < 2.4 * lsz && ((l[q].u0 - lu0).abs() < lsz || ((l[q].u0 + l[q].u1) / 2.0 - lc).abs() < lsz)) {
            let x = &l[b];
            if (x.role == "text" || x.role == "heading") && x.size < lsz && nwords(&x.text) <= 6 && !RE_PC_END.is_match(&x.text) { let s = whole("job_title", x, 0.8); let x = &mut l[b]; x.role = "job_title"; x.conf_role = 0.8; x.spans = vec![s]; }
        }
    }
    for x in l.iter_mut() { if x.role == "signature" { x.spans = vec![whole("signature", x, 0.8)]; } }
    for x in l.iter_mut() {
        if !RE_ROLES_JR.is_match(x.role) { continue; }
        for (a, b, conf) in job_runs(&x.text) {
            if x.role == "subject" || (x.role == "label_value" && x.spans.len() == 1 && x.spans[0].role == "subject") {
                if let Some(p) = x.spans.iter().position(|q| q.role == "subject") { if x.spans[p].a <= a && b <= x.spans[p].b { x.spans.remove(p); } }
            }
            if x.spans.iter().any(|q| q.a < b && a < q.b) { continue; }
            x.spans.push(Tramo { role: "job_title", a, b, value: sl(&x.ch, a, b), label: None, conf }); x.spans.sort_by_key(|s| s.a);
        }
    }
    for x in l.iter_mut() { if x.cell.is_some() && x.spans.is_empty() && RE_QTY.is_match(x.text.trim()) { x.role = "value"; x.spans = vec![whole("quantity", x, 0.85)]; } }
}

// ---- variables
fn vname(r: &str) -> &'static str {
    match r { "person_name" | "signature" => "nombre", "organization" => "empresa", "email" => "correo", "url" => "web", "phone" => "telefono", "date" => "fecha", "due_date" => "vencimiento", "doc_number" => "numero", "tax_id" => "nif", "iban" => "iban",
        "address" => "direccion", "job_title" => "cargo", "amount" => "importe", "amount_subtotal" => "subtotal", "amount_tax" => "impuesto", "amount_total" => "total", "quantity" => "cantidad", "percent" => "porcentaje", "year_range" => "periodo",
        "customer" => "cliente", "subject" => "asunto", "payment_method" => "forma_pago", "value" => "campo", "course" => "curso", _ => "campo" }
}
pub fn case_of(t: &str) -> &'static str { if has_letter(t) && t == t.to_uppercase() && t != t.to_lowercase() { "upper" } else if t == t.to_lowercase() && has_letter(t) { "lower" } else { "as-is" } }
fn fam_role(r: &'static str) -> &'static str { if r == "signature" || r == "customer" { "person_name" } else { r } }
fn vkey(role: &str, v: &str) -> String { format!("{}|{}", if role == "signature" { "person_name" } else { role }, norm(v)) }
static RE_VSHARE: LazyLock<Regex> = LazyLock::new(|| re(r"^(?:person_name|organization|job_title|email|phone|url|course)$"));
pub fn vars(l: &[Linea]) -> Vec<Variable> {
    let mut vs: Vec<Variable> = Vec::new(); let mut by: std::collections::HashMap<String, usize> = Default::default();
    for x in l { for s in &x.spans {
        if s.value.trim().is_empty() { continue; } let k = vkey(fam_role(s.role), &s.value);
        let vi = *by.entry(k).or_insert_with(|| { vs.push(Variable { name: String::new(), role: fam_role(s.role), value: s.value.clone(), inst: vec![], conf: 0.0, shared: false }); vs.len() - 1 });
        let v = &mut vs[vi]; v.inst.push(Inst { line: x.i, a: s.a, b: s.b, case: case_of(&s.value), role: s.role, label: s.label.clone(), inside: false }); v.conf = v.conf.max(if s.conf != 0.0 { s.conf } else { 0.7 });
    } }
    for vi in 0..vs.len() {
        if !RE_VSHARE.is_match(vs[vi].role) || vs[vi].value.chars().count() < 4 { continue; }
        let nv = cs(&norm(&vs[vi].value)); let vk = vkey(vs[vi].role, &vs[vi].value);
        for x in l {
            let nt = cs(&norm(&x.text)); let mut from = 0;
            while let Some(at) = index_of(&nt, &nv, from) {
                from = at + nv.len(); let (a, b) = (at, at + nv.len());
                let pre = if a > 0 { x.ch.get(a - 1) } else { None }; let post = x.ch.get(b);
                if pre.map_or(false, |c| c.is_alphanumeric()) || post.map_or(false, |c| c.is_alphanumeric()) { continue; }
                if vs[vi].inst.iter().any(|q| q.line == x.i && q.a < b && a < q.b) || x.spans.iter().any(|s| s.a < b && a < s.b && vkey(fam_role(s.role), &s.value) != vk && s.b - s.a > b - a) { continue; }
                let role = vs[vi].role; vs[vi].inst.push(Inst { line: x.i, a, b, case: case_of(&sl(&x.ch, a, b)), role, label: None, inside: true });
                if nv.is_empty() { break; }
            }
        }
    }
    const ORDER: [&str; 12] = ["person_name", "job_title", "organization", "email", "phone", "url", "address", "date", "due_date", "doc_number", "tax_id", "iban"];
    let rank = |r: &str| ORDER.iter().position(|&o| o == r).map(|p| p + 1).unwrap_or(99);
    vs.sort_by(|a, b| rank(a.role).cmp(&rank(b.role)).then(a.inst.iter().map(|q| q.line).min().cmp(&b.inst.iter().map(|q| q.line).min())));
    let mut used: std::collections::HashMap<&str, usize> = Default::default();
    for v in vs.iter_mut() { let base = vname(v.role); let n = used.entry(base).or_insert(0); *n += 1; v.name = if *n == 1 { base.to_string() } else { format!("{base}_{n}") };
        let mut ls: Vec<usize> = v.inst.iter().map(|q| q.line).collect(); ls.sort(); ls.dedup(); v.shared = ls.len() > 1; }
    vs
}

// ---- números y cuentas
#[derive(Clone, Debug)]
pub struct NumFmt { pub cur: Option<String>, pub pre: bool, pub sp: bool, pub dec: Option<char>, pub nd: usize, pub ths: String, pub val: Option<f64> }
static RE_CURANY: LazyLock<Regex> = LazyLock::new(|| re(r"€|EUR|USD|\$|£"));
static RE_PRESP: LazyLock<Regex> = LazyLock::new(|| re(r"^(?:€|\$|£)\s"));
static RE_POSTSP: LazyLock<Regex> = LazyLock::new(|| re(r"\s(?:€|EUR|USD|\$|£)$"));
static RE_DECC: LazyLock<Regex> = LazyLock::new(|| re(r",[0-9]{1,2}$"));
static RE_DECP: LazyLock<Regex> = LazyLock::new(|| re(r"\.[0-9]{1,2}$"));
static RE_SP3: LazyLock<Regex> = LazyLock::new(|| re(r"\s[0-9]{3}"));
static RE_TH3: LazyLock<Regex> = LazyLock::new(|| re(r"[.,][0-9]{3}"));
static RE_JSNUM: LazyLock<Regex> = LazyLock::new(|| re(r"^[+-]?(?:[0-9]+\.?[0-9]*|\.[0-9]+)(?:[eE][+-]?[0-9]+)?$"));
fn js_number(s: &str) -> f64 { let t = s.trim(); if t.is_empty() { 0.0 } else if RE_JSNUM.is_match(t) { t.parse().unwrap_or(f64::NAN) } else { f64::NAN } }
pub fn num_fmt(s: &str) -> NumFmt {
    let t = s.trim(); let cur = RE_CURANY.find(t).map(|m| m.as_str().to_string()); let pre = cur.as_ref().map_or(false, |c| t.find(c.as_str()) == Some(0));
    let sp = if cur.is_some() { if pre { RE_PRESP.is_match(t) } else { RE_POSTSP.is_match(t) } } else { false };
    let num = RE_CURANY.replace_all(t, "").trim().to_string();
    let dec = if RE_DECC.is_match(&num) { Some(',') } else if RE_DECP.is_match(&num) { Some('.') } else { None };
    let nd = dec.map_or(0, |d| num.split(d).last().unwrap_or("").chars().count());
    let ths: String = match dec { Some(',') => if num.contains('.') { ".".into() } else if RE_SP3.is_match(&num) { " ".into() } else { "".into() },
        Some(_) => if num.contains(',') { ",".into() } else { "".into() },
        None => RE_TH3.find(&num).map(|m| m.as_str().chars().next().map(String::from).unwrap_or_default()).unwrap_or_default() };
    let mut n2: String = if ths.is_empty() { num.clone() } else if ths == " " { num.chars().filter(|c| !c.is_whitespace() && *c != '|').collect() } else { num.replace(ths.trim(), "") };
    if let Some(d) = dec { if let Some(p) = n2.find(d) { n2.replace_range(p..p + d.len_utf8(), "."); } }
    let v = js_number(&n2);
    NumFmt { cur, pre, sp, dec, nd, ths, val: if v.is_finite() { Some(v) } else { None } }
}
fn jround(x: f64) -> f64 { (x + 0.5).floor() }
fn cents(v: f64) -> f64 { jround(v * 100.0) }
fn round_mode(exact: f64, got: f64) -> Option<&'static str> {
    let modes: [(&str, fn(f64) -> f64); 4] = [("half_up", |x| (x + 0.5 + 1e-9).floor()), ("half_even", |x| { let f = x.floor(); let d = x - f; if (d - 0.5).abs() < 1e-9 { if f % 2.0 != 0.0 { f + 1.0 } else { f } } else { jround(x) } }),
        ("down", |x| (x + 1e-9).floor()), ("up", |x| (x - 1e-9).ceil())];
    modes.iter().find(|(_, f)| f(exact) == got).map(|x| x.0)
}
static RE_AMTQ: LazyLock<Regex> = LazyLock::new(|| re(r"^amount|^quantity$"));
static RE_PCT: LazyLock<Regex> = LazyLock::new(|| re(r"([0-9]+(?:[.,][0-9]+)?)\s*%"));
pub fn relations(l: &[Linea], vs: &[Variable]) -> Vec<Relacion> {
    let mut rel = Vec::new();
    let v_of = |li: usize, s: &Tramo| vs.iter().find(|v| v.inst.iter().any(|q| q.line == l[li].i && q.a == s.a && q.b == s.b));
    let mut rows_of: Vec<((usize, usize), Vec<usize>)> = Vec::new();
    for (k, x) in l.iter().enumerate() { if let Some(c) = &x.cell { let key = (c.table, c.row); match rows_of.iter_mut().find(|r| r.0 == key) { Some(r) => r.1.push(k), None => rows_of.push((key, vec![k])) } } }
    struct Num<'a> { li: usize, s: &'a Tramo, v: f64 }
    let amt = |k: usize| -> Option<Num> { let s = l[k].spans.iter().find(|q| RE_AMTQ.is_match(q.role))?; let f = num_fmt(&s.value); Some(Num { li: k, s, v: f.val? }) };
    let mut items: Vec<Num> = Vec::new();
    for (_, cells) in &rows_of {
        let mut nums: Vec<Num> = cells.iter().filter_map(|&k| amt(k)).collect(); nums.sort_by(|a, b| fcmp(l[a.li].u0, l[b.li].u0)); if nums.len() < 3 { continue; }
        let k = nums.len() - 1; let mut done = false;
        for i in 0..nums.len() { if done { break; } for j in 0..nums.len() { if i == j || j == k || i == k { continue; }
            let (q, p, r) = (&nums[i], &nums[j], &nums[k]);
            if cents(q.v * p.v) == cents(r.v) && l[q.li].u0 < l[p.li].u0 {
                if let (Some(a), Some(b), Some(c)) = (v_of(q.li, q.s), v_of(p.li, p.s), v_of(r.li, r.s)) { rel.push(Relacion { kind: "product", of: vec![a.name.clone(), b.name.clone()], result: c.name.clone(), pct: None, round: None }); }
                done = true; break;
            } } }
        if done { let r = nums.swap_remove(k); items.push(r); }
    }
    let labeled = |r: &str| vs.iter().find(|v| v.role == r);
    let (sub, tax, tot) = (labeled("amount_subtotal"), labeled("amount_tax"), labeled("amount_total"));
    let num = |v: Option<&Variable>| v.and_then(|v| num_fmt(&v.value).val).unwrap_or(0.0);
    if let Some(sv) = sub { if !items.is_empty() && cents(items.iter().fold(0.0, |t, r| t + r.v)) == cents(num(sub)) {
        let of: Vec<String> = items.iter().filter_map(|r| v_of(r.li, r.s).map(|v| v.name.clone())).collect(); rel.push(Relacion { kind: "sum", of, result: sv.name.clone(), pct: None, round: None }); } }
    if let (Some(sv), Some(tv)) = (sub, tax) {
        let lab = tv.inst.iter().find_map(|q| q.label.clone()).filter(|s| !s.is_empty()).or_else(|| l.iter().find(|x| x.label_of.map_or(false, |lo| l[lo].spans.iter().any(|s| v_of(lo, s).map_or(false, |v| std::ptr::eq(v, tv))))).map(|x| x.text.clone())).unwrap_or_default();
        if let Some(m) = RE_PCT.captures(&lab) { let pct: f64 = m[1].replace(',', ".").parse().unwrap_or(f64::NAN);
            if pct.is_finite() { if let Some(round) = round_mode(cents(num(sub)) * pct / 100.0, cents(num(tax))) { rel.push(Relacion { kind: "percent", of: vec![sv.name.clone()], result: tv.name.clone(), pct: Some(pct), round: Some(round) }); } } }
    }
    if let (Some(sv), Some(tv), Some(ov)) = (sub, tax, tot) { if cents(num(sub) + num(tax)) == cents(num(tot)) { rel.push(Relacion { kind: "sum", of: vec![sv.name.clone(), tv.name.clone()], result: ov.name.clone(), pct: None, round: None }); } }
    else if let (Some(sv), Some(ov), None) = (sub, tot, tax) { if cents(num(sub)) == cents(num(tot)) { rel.push(Relacion { kind: "sum", of: vec![sv.name.clone()], result: ov.name.clone(), pct: None, round: None }); } }
    rel
}

// ---- tipo
static RE_T_FACT: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"{B}factura{B}|{B}invoice{B}")));
static RE_T_FISC: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"{B}(?:iva|subtotal|base imponible|vencimiento|importe|total|nif|cif|iban){B}")));
static RE_T_CARTA: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"{B}(?:me dirijo|candidatura|asunto|quedo a (?:su|tu) disposicion|adjunto){B}")));
static RE_T_CV: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"{B}(?:experiencia|formacion|educacion|habilidades|idiomas|perfil profesional|competencias|skills|education|experience){B}")));
static RE_T_CERT: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"{B}(?:certificado|certifica|diploma|constancia|se otorga|reconocimiento|aprovechamiento|acredita){B}")));
static RE_T_FORM: LazyLock<Regex> = LazyLock::new(|| re(r"_{4,}|\.{6,}"));
static RE_T_CONTR: LazyLock<Regex> = LazyLock::new(|| re(&format!(r"{B}(?:contrato|clausula|las partes|reunidos|exponen|acuerdan|arrendador|arrendatario|firmado){B}")));
pub fn doc_type(l: &[Linea], bl: &[Bloque], nt: usize, w: f64, h: f64, cu: f64) -> Tipo {
    let txt = norm(&l.iter().map(|x| x.text.as_str()).collect::<Vec<_>>().join("\n"));
    let has = |r: &Regex| r.find_iter(&txt).count() as f64; let roles = |r: &str| l.iter().filter(|x| x.role == r).count() as f64; let ar = w / h.max(1.0);
    let ents = |r: &str| l.iter().map(|x| x.spans.iter().filter(|s| s.role == r).count()).sum::<usize>() as f64;
    let mut s: Vec<(String, f64, Vec<String>)> = Vec::new();
    let mut add = |k: &str, v: f64, why: &str| { let i = match s.iter().position(|x| x.0 == k) { Some(i) => i, None => { s.push((k.into(), 0.0, vec![])); s.len() - 1 } }; s[i].1 += v; if v > 0.0 { s[i].2.push(why.into()); } };
    let n = l.len() as f64;
    add("factura", 3.0 * has(&RE_T_FACT).min(2.0), "dice «factura»"); add("factura", 1.2 * has(&RE_T_FISC).min(4.0), "importes, impuestos y datos fiscales");
    add("factura", if nt > 0 { 2.0 } else { 0.0 }, "tiene una tabla"); add("factura", (0.4 * ents("amount")).min(3.0), "varios importes");
    add("carta", 2.5 * roles("salutation"), "saludo"); add("carta", 2.5 * roles("closing"), "despedida"); add("carta", 1.5 * (bl.iter().filter(|b| b.kind == "paragraph").count() as f64).min(3.0), "párrafos");
    add("carta", if has(&RE_T_CARTA) > 0.0 { 2.0 } else { 0.0 }, "fórmulas de carta");
    add("curriculum", 1.6 * has(&RE_T_CV).min(5.0), "secciones de currículum");
    add("curriculum", (0.8 * ents("year_range")).min(3.0), "periodos de años");
    add("certificado", 3.0 * has(&RE_T_CERT).min(2.0), "dice «certificado» u «otorga»");
    add("certificado", if ar > 1.2 && l.iter().filter(|x| ((x.u0 + x.u1) / 2.0 - cu).abs() < 0.06 * w).count() as f64 >= 0.6 * n { 2.0 } else { 0.0 }, "apaisado y centrado");
    add("tarjeta", if n <= 14.0 && ents("phone") + ents("email") + ents("url") >= 2.0 { 3.0 } else { 0.0 }, "pocas líneas con teléfono, correo o web");
    add("tarjeta", if ar > 1.4 && ar < 1.95 && n <= 14.0 { 1.5 } else { 0.0 }, "proporción de tarjeta");
    add("formulario", (0.5 * l.iter().filter(|x| x.role == "label_value" || x.role == "label").count() as f64).min(4.0) + if has(&RE_T_FORM) > 0.0 { 2.0 } else { 0.0 }, "muchas etiquetas con su valor");
    add("contrato", 2.0 * has(&RE_T_CONTR).min(3.0), "cláusulas y partes");
    add("documento empresarial", 1.0 + if l.iter().any(|x| x.role == "organization") { 1.0 } else { 0.0 }, "texto de empresa");
    let mut ranked = s.clone(); ranked.sort_by(|a, b| fcmp(b.1, a.1));
    let (t1, s1, ev) = ranked.first().cloned().unwrap_or(("documento empresarial".into(), 1.0, vec![])); let s2 = ranked.get(1).map_or(0.0, |x| x.1);
    let conf = (s1 / (s1 + s2 + 1.0)).min(0.99).max(0.3);
    Tipo { r#type: t1, confidence: (conf * 1000.0).round() / 1000.0, evidence: ev, scores: ranked.iter().map(|x| (x.0.clone(), (x.1 * 100.0).round() / 100.0)).collect() }
}

/// docAnalyze: todo lo anterior sobre las líneas con fuente, en la ventana (w × h) de la imagen.
pub fn analizar(rows: &[Entrada], w: f64, h: f64) -> Analisis {
    let (mut l, th) = geom(rows); let (c, s) = (th.cos(), th.sin()); let cu = c * (w / 2.0) + s * (h / 2.0);
    let b = blocks(&mut l); let o = order(&b); let t = tables(&mut l);
    roles(&mut l, &b);
    let v = vars(&l); let r = relations(&l, &v); let tipo = doc_type(&l, &b, t.len(), w, h, cu);
    Analisis { l, th, b, o, t, v, r, tipo }
}
