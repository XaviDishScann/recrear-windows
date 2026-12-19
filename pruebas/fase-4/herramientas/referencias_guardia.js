// Referencias de Chrome 153 para la fase 6 (rama gpu-fase5): abre cada archivo de ./entradas en la app web como
// «Original» (igual que elegirlo con el botón) y guarda lo que la app tiene después:
//   salida/<archivo>.json  {abierto, w, h, dpi, pdf, vec, nota}
//   salida/<archivo>.rgba  los píxeles de rlOrig() (A.w × A.h × 4 bytes, RGBA), solo si se abrió
// Uso: node referencias.js RAIZ_DE_LA_APP_WEB [--chrome RUTA_AL_EJECUTABLE] [--desde N]
// (RAIZ = la carpeta con index.html). Se puede cortar y seguir: salta los archivos que ya tienen .json.
const {chromium} = require('playwright');
const fs = require('fs'), path = require('path'), http = require('http');
const args = process.argv.slice(2), opt = (k, d) => { const i = args.indexOf(k); return i < 0 ? d : args[i + 1]; };
const ROOT = path.resolve(args.find(a => !a.startsWith('--') && a !== opt('--chrome') && a !== opt('--desde')) || '.');
const AQUI = '/mnt/project-files/recrear-windows/gpu/fase6', IN = path.join(AQUI, 'entradas'), OUT = path.join(AQUI, 'salida'); fs.mkdirSync(OUT, {recursive: true});
const MIME = {'.html': 'text/html', '.js': 'text/javascript', '.mjs': 'text/javascript', '.wasm': 'application/wasm', '.json': 'application/json', '.css': 'text/css'};
(async () => {
  const srv = await new Promise(res => { const s = http.createServer((q, r) => { const p = path.join(ROOT, decodeURIComponent(q.url.split('?')[0])); if (!p.startsWith(ROOT) || !fs.existsSync(p) || fs.statSync(p).isDirectory()) { r.writeHead(404); r.end(); return; } r.writeHead(200, {'Content-Type': MIME[path.extname(p)] || 'application/octet-stream'}); fs.createReadStream(p).pipe(r); }); s.listen(0, () => res(s)); });
  const lanzar = () => chromium.launch(opt('--chrome') ? {executablePath: opt('--chrome')} : {});
  { const b0 = await lanzar(); console.log('Chrome', b0.version()); await b0.close(); }
  const files = fs.readdirSync(IN).sort().slice(+opt('--desde', 0));
  for (const f of files) {
    const dest = path.join(OUT, f + '.json'); if (fs.existsSync(dest)) continue;
    const b = await lanzar(); // un navegador por archivo (con --single-process cerrar el contexto lo cierra)
    const ctx = await b.newContext({viewport: {width: 1400, height: 900}, deviceScaleFactor: 1});
    await ctx.route(/fonts\.(googleapis|gstatic)\.com/, r => r.fulfill({status: 404, body: ''}));
    const p = await ctx.newPage(); let out;
    try {
      await p.goto(`http://127.0.0.1:${srv.address().port}/index.html`);
      await p.setInputFiles('#fileA', path.join(IN, f));
      // abierto (A puesto) o aviso en #note; los PDF tardan en pintarse
      await p.waitForFunction(() => { const a = window.__cmp.A(); return (a && a.w) || /No pude|no se puede|Guárdalo|prueba con/i.test(document.getElementById('note').textContent); }, null, {timeout: 600000, polling: 300}).catch(() => {});
      await p.waitForTimeout(1500);
      out = await p.evaluate(() => { const a = window.__cmp.A(); return {abierto: !!(a && a.w), w: a && a.w, h: a && a.h, dpi: a && a.dpi || 0, pdf: !!(a && a.pdfRef), vec: !!(a && a.vec), nota: document.getElementById('note').textContent.slice(0, 300)}; });
      if (out.abierto) {
        const b64 = await p.evaluate(() => { const d = rlOrig(); let s = ''; for (let i = 0; i < d.length; i += 32768) s += String.fromCharCode.apply(null, d.subarray(i, i + 32768)); return btoa(s); });
        fs.writeFileSync(path.join(OUT, f + '.rgba'), Buffer.from(b64, 'base64'));
      }
    } catch (e) { out = {error: String(e.message).slice(0, 300)}; }
    fs.writeFileSync(dest, JSON.stringify(out)); console.log(f, JSON.stringify(out).slice(0, 160));
    await ctx.close().catch(() => {}); await b.close().catch(() => {});
  }
  srv.close();
})();
