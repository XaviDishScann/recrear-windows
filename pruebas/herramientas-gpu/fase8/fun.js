// Vectores de prueba para las funciones de conectar y nombrar de la Generación por lotes, con el resultado de la web.
const fs = require('fs');
const html = fs.readFileSync('/home/claude/web/Recrear/index.html', 'utf8');
const cut = (a, b) => { const i = html.indexOf(a), j = html.indexOf(b, i); if (i < 0 || j < 0) throw new Error('no encuentro ' + a); return html.slice(i, j); };
const src = cut('const lotNorm =', '\n\n// ---- leer') + '\n' + cut('// conectar sola cada variable', '// los datos de un registro como los lee la plantilla') + '\n' +
  cut('function lotData(', '// con los datos de un registro puestos') + '\n' + cut('// el nombre de cada archivo', '// ---- dibujar un registro');
const tbVal = html.slice(html.indexOf('function tbVal('), html.indexOf('\n', html.indexOf('function tbVal(')));
const LOT = { rows: [], map: {}, o: {}, head: true, kind: 'csv' }; let SAVED = {};
let VARS = [];
const L = new Function('LOT', 'localStorage', 'lotSaved', 'VARSF', 'const lotVars = VARSF;\n' + tbVal + '\n' + src + '\nreturn {lotNorm, lotAuto, lotTxtOk, lotCol, lotTf, lotVal, lotData, lotName, lotParseRange, lotRangeText};')(LOT, { getItem: () => null }, null, () => VARS.map(name => ({ name })));
// lotAuto llama a lotSaved(): la sustituimos por la del caso
const L2 = new Function('LOT', 'SAVEDF', tbVal + '\n' + src.replace('const saved = lotSaved()', 'const saved = SAVEDF()') + '\nreturn {lotAuto};')(LOT, () => SAVED);
let seed = 7; const rnd = () => (seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648; const pick = a => a[Math.floor(rnd() * a.length)];
const textos = ['', ' ', 'hola', 'Hola Mundo', '  dos  espacios  ', 'JOSÉ ñandú', 'straße', 'ΟΔΥΣΣΕΥΣ', 'İstanbul', 'o\'neil-smith', 'l’été (paris)', '«hola» "adiós"', 'mc-donald', 'ǅemal', 'ﬁn', 'a\u00a0b\u3000c', 'x\ty\nz', '123abc', 'éA', 'ΣΑΣ σας', 'ß', 'Ǆ', 'ﬀ', '\ufeffbom', 'àÀ', '1-2', 'a/b', 'élan—vital', '¿qué?', 'Ω', 'ﾟ', 'Ⅻ', '𝒜bc', 'a\u0301', 'ῼ', 'ŉ'];
const out = { norm: [], tf: [], range: [], rtext: [], txt: [], col: [], val: [], auto: [], data: [], name: [] };
for (const t of textos) { out.norm.push([t, L.lotNorm(t)]); for (const f of ['trim', 'upper', 'lower', 'title', 'none', 'x']) out.tf.push([t, f, L.lotTf(t, f)]); }
const rangos = ['', 'todas', 'Todo', '*', '1', '1-3', '3-1', '5,1-3', '2-', '-2', '1a4', '1–3', ' 1 , 2 ; 3 ', '0', '0-2', '99', '1-99', '007', 'abc', '1-2-3', '1 - 3', '10-', '-', ',,', '2,2,2', '1e2', '٣', '00-00', '3-', '4a', 'a4'];
for (const r of rangos) for (const n of [0, 1, 5, 12]) { const s = L.lotParseRange(r, n); out.range.push([r, n, [...s]]); out.rtext.push([[...s], n, L.lotRangeText(s, n)]); }
const colsets = [['nombre', 'Cargo', 'Teléfono', 'e-mail'], ['Name', 'Job Title', 'Company', 'Phone', 'Email', 'Web', 'Address', 'ID'], ['1', '2', 'toString', 'constructor', 'a b', 'A_B'], ['NOMBRE COMPLETO', 'nombre', 'nombres'], ['cli', 'clientes', 'tel.', 'movil'], ['', 'x', 'xy', 'xyz'], []];
const varsets = [['nombre', 'cargo', 'telefono', 'correo'], ['empresa.nombre', 'persona.tel', 'web', 'direccion'], ['n', 'id', 'xy', 'codigo'], ['fullName', 'title', 'mobile'], ['toString', 'a.b.c', 'a.b', 'nombre']];
for (const cols of colsets) for (const vars of varsets) for (const sv of [{}, { nombre: { kind: 'col', col: cols[0], tf: 'upper' }, cargo: { kind: 'txt', txt: '{{ ' + (cols[1] || 'zz') + ' }} y {{Nombre}}', tf: 'title' }, web: { kind: 'none', tf: 'lower' }, telefono: { kind: 'col', col: 'no-existe' } }]) {
  SAVED = sv; out.auto.push([vars, cols, sv, L2.lotAuto(vars.map(name => ({ name })), cols)]);
}
const filas = [{ nombre: 'Ana', Cargo: ' jefa ', 'Teléfono': '', 'e-mail': 'a@x' }, { '1': 'uno', '2': '', toString: 'ts', constructor: '', 'a b': ' x  y ', A_B: 'ab' }, { Name: 'luis', 'Job Title': 'dev', Company: 'ACME', Phone: '555', Email: '', Web: '', Address: 'calle 1', ID: '07' }];
const txts = ['{{nombre}}', '{{ nombre }} - {{cargo}}', '+{{telefono}}', '{{Teléfono}}', '{{TELEFONO}}  ,  {{e-mail}}', '·{{x}}·', '{{toString}}', '{{__proto__}}', '{{constructor}}', 'fijo', '', '{{a b}}  y   {{ab}}', '{{1}}{{2}}', '{{ }}', '{{a{b}}', '{{Name}}, {{Company}} | {{Phone}} /', ' - {{Email}} - '];
for (const row of filas) {
  const cols = Object.keys(row);
  for (const t of txts) { out.txt.push([t, cols, L.lotTxtOk(t, cols)]); for (const tf of ['none', 'trim', 'upper', 'title', undefined]) { const m = { kind: 'txt', txt: t, tf }; out.val.push([m, Object.entries(row), L.lotVal(m, row) ?? null]); } }
  for (const c of [...cols, 'nombre', 'NOMBRE', 'telefono', 'toString', '__proto__', 'hasOwnProperty', 'nada', 'ab', 'id']) { out.col.push([Object.entries(row), c, (v => v === undefined ? null : String(v))(L.lotCol(row, c))]); for (const tf of ['none', 'trim', 'lower', 'title']) { const m = { kind: 'col', col: c, tf }; out.val.push([m, Object.entries(row), (v => v === undefined ? null : v)(L.lotVal(m, row))]); } }
  out.val.push([{ kind: 'none' }, Object.entries(row), null]);
  for (const missing of ['empty', 'hide', 'keep', 'fill']) {
    const vars = ['nombre', 'cargo', 'datos.tel', 'datos.web', 'x.y.z', 'toString', 'nada']; VARS = vars;
    LOT.rows = [row]; LOT.o = { missing, fill: '—', pattern: '', safe: false };
    LOT.map = { nombre: { kind: 'col', col: cols[0], tf: 'title' }, cargo: { kind: 'txt', txt: '{{' + cols[1] + '}}', tf: 'trim' }, 'datos.tel': { kind: 'col', col: cols[2] || 'q' }, 'datos.web': { kind: 'txt', txt: 'www.{{' + (cols[3] || 'q') + '}}' }, 'x.y.z': { kind: 'none' }, toString: { kind: 'col', col: cols[0] } };
    const D = L.lotData(0, vars.map(name => ({ name })));
    out.data.push([Object.entries(row), vars, LOT.map, { missing, fill: '—' }, JSON.stringify(D.d), D.miss]);
    for (const pat of ['', '{{n}}_{{nombre}}', '{{fila}}-{{NOMBRE}}', '{{datos.tel}}.pdf', '{{cargo}}/{{x.y.z}}:*?', '  ..{{nada}}__ ', '{{Teléfono}}{{e-mail}}', '{{toString}}', '{{datos}}', 'ñandú café {{n}}', '{{1}} {{ a b }}\t\r\n{{2}}', 'x'.repeat(130) + '{{n}}', '😀'.repeat(70), '{{nombre}}.PNG', '{{ fecha }}', '{{__proto__.toString}}', '{{datos.toString}}', '...']) {
      for (const safe of [false, true]) for (const head of [true, false]) {
        LOT.o.pattern = pat; LOT.o.safe = safe; LOT.head = head; LOT.kind = head ? 'csv' : 'json';
        const nm = L.lotName(0, 3, 120, 'pdf');
        out.name.push([Object.entries(row), vars, LOT.map, { missing, fill: '—' }, pat, safe, head, nm]);
      }
    }
  }
}
const d = new Date(); out.hoy = [d.getFullYear(), d.getMonth() + 1, d.getDate()];
fs.writeFileSync('/home/claude/w/lot/fun.json', JSON.stringify(out));
console.log(Object.fromEntries(Object.entries(out).map(([k, v]) => [k, v.length])));
