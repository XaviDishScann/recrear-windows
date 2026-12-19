const fs = require('fs'); const html = fs.readFileSync('/home/claude/web/Recrear/index.html', 'utf8');
const i = html.indexOf('const QRX = (() => {'), j = html.indexOf('return {encode, capacity, versionFor, pathD, ECL};', i);
const tbVal = html.slice(html.indexOf('function tbVal('), html.indexOf('\n', html.indexOf('function tbVal(')));
const tbv = html.slice(html.indexOf('const TB_VAR ='), html.indexOf('\n', html.indexOf('const TB_VAR =')));
const qrv = html.slice(html.indexOf('function qrVars('), html.indexOf('\n', html.indexOf('function qrVars(')));
const qrt = html.slice(html.indexOf('function qrText('), html.indexOf('const QR_CACHE'));
const n4 = html.slice(html.indexOf('const n4 ='), html.indexOf('\n', html.indexOf('const n4 =')));
const Q = new Function(html.slice(i, j) + 'return {encode, capacity, versionFor, pathD, ECL};})();\n' + tbVal + '\n' + tbv + '\n' + qrv + '\n' + qrt + '\n' + n4 + '\nreturn {QRX, qrText, n4};')();
const out = { cap: [], ver: [], path: [], n4: [], text: [] };
for (const e of ['L', 'M', 'Q', 'H']) for (let v = 1; v <= 40; v++) for (const k of ['byte', 'num', 'alnum']) out.cap.push([v, e, k, Q.QRX.capacity(v, e, k)]);
for (const e of ['L', 'M', 'Q', 'H']) for (const len of [0, 1, 2, 7, 17, 25, 100, 271, 272, 1000, 1273, 2331, 2953, 2954, 5000, 0.5, 16.9, -3, 1e9]) out.ver.push([len, e, Q.QRX.versionFor(len, e)]);
let seed = 3; const rnd = () => (seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648;
for (let t = 0; t < 60; t++) { const n = 1 + Math.floor(rnd() * 30), M = Array.from({ length: n }, () => Array.from({ length: n }, () => rnd() < 0.5)); const x = rnd() * 1000 - 300, y = rnd() * 777, m = 0.1 + rnd() * 9.9; out.path.push([M, x, y, m, Q.QRX.pathD(M, x, y, m, Q.n4), Q.QRX.pathD(M, x, y, m)]); }
for (const v of [0, 1, -1, 0.00005, 0.00004999, 1.23456789, -1.00005, 123456.78905, 1e21, 1e-7, 2.5e-5, 1/3, 99999.99995, -0, 1e300]) out.n4.push([v, Q.n4(v)]);
const D = { nombre: 'Ana', web: 'ex.com', id: '07', datos: { tel: '555' }, vacio: '', toString: 'ts' };
for (const tpl of ['', 'fijo', 'https://{{web}}/{{id}}', '{{ nombre }}', '{{falta}}', '{{datos.tel}}-{{datos}}', '{{toString}} {{constructor}} {{__proto__}}', '{{a b}}', '{{ñ1_x.y-z}}', '{{vacio}}x', '{{id}}{{id}}', '{{nombre}} y {{falta}}'])
  for (const d of [D, undefined, {}]) for (const preview of [false, true]) { const r = Q.qrText({ data: tpl }, { data: d, preview }); out.text.push([tpl, d === undefined ? null : JSON.stringify(d), preview, r.text, r.missing, r.sample]); }
fs.writeFileSync('/home/claude/w/lot/qrfun.json', JSON.stringify(out)); console.log(Object.fromEntries(Object.entries(out).map(([k, v]) => [k, v.length])));
