// Lee archivos de datos con las funciones reales de la Generación por lotes (copiadas de index.html al vuelo).
const fs = require('fs');
const html = fs.readFileSync('/home/claude/web/Recrear/index.html', 'utf8');
const a = html.indexOf('const lotNorm ='), b = html.indexOf('// ---- la plantilla: sus variables');
const src = html.slice(a, b);
const { DOMParser } = require('@xmldom/xmldom');
// xmldom no trae contains(); los demás métodos que usa la web sí
const proto = Object.getPrototypeOf(new DOMParser().parseFromString('<a/>', 'application/xml').documentElement);
let P = proto; while (P && !Object.prototype.hasOwnProperty.call(P, 'appendChild')) P = Object.getPrototypeOf(P);
(P || proto).contains = function (n) { for (let x = n; x; x = x.parentNode) if (x === this) return true; return false; };
global.window = { pako: require('/home/claude/web/Recrear/libs/pako.min.js') };
global.DOMParser = class { parseFromString(t, m) { return new DOMParser().parseFromString(t, m); } };
global.LIB = ''; global.loadScript = async () => {};
const LOT = { head: true, o: {} };
const lib = new Function('LOT', 'localStorage', src + '\nreturn {lotNorm, lotText, lotCSVRows, lotSep, lotJSONRows, lotUnzip, lotXLSX, lotTable, lotRead};')(LOT, { getItem: () => null });
const usv = s => String(s).toWellFormed();
const tabla = t => ({ cols: t.cols.map(usv), rows: t.rows.map(r => Object.entries(r).map(([k, v]) => [usv(k), usv(v)])) });
(async () => {
  for (const p of process.argv.slice(2)) {
    const name = p.split('/').pop().replace(/^\d+__/, '');
    const buf = fs.readFileSync(p); const ab = buf.buffer.slice(buf.byteOffset, buf.byteOffset + buf.length);
    let r;
    try {
      const R = await lib.lotRead({ arrayBuffer: async () => ab, name });
      if (R.kind === 'xlsx') { const si = R.sheets.reduce((b, s, i, a) => s.grid.length > a[b].grid.length ? i : b, 0);
        r = { kind: 'xlsx', sheets: R.sheets.map(s => ({ name: s.name, grid: s.grid.map(row => Array.from(row, v => v === undefined ? null : v)) })), si, t1: tabla(lib.lotTable(R.sheets[si].grid, true)), t0: tabla(lib.lotTable(R.sheets[si].grid, false)) }; }
      else if (R.kind === 'json') r = { kind: 'json', t: tabla(R.table) };
      else { const s = lib.lotSep(R.text), g = lib.lotCSVRows(R.text, s); r = { kind: 'csv', text: R.text, sep: s, t1: tabla(lib.lotTable(g, true)), t0: tabla(lib.lotTable(g, false)) }; }
    } catch (e) { r = { err: usv(String(e && e.message)) }; }
    console.log(JSON.stringify({ p, r }));
  }
})();
