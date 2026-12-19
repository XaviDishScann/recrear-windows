// Saca de index.html las funciones de formatos tal cual y las prueba sobre archivos: imprime una línea JSON por archivo.
const fs = require('fs'), crypto = require('crypto');
const html = fs.readFileSync(process.argv[2], 'utf8');
const trozo = (ini, fin) => { const a = html.indexOf(ini); const b = html.indexOf(fin, a); if (a < 0 || b < 0) throw new Error('no encuentro ' + ini); return html.slice(a, b); };
const src = trozo('async function fmtSniff(file)', 'const FMT_GUIA') + trozo('function fmtPSD(buf)', 'async function fmtGunzip');
let ultimo = null;
const mk = (w, h) => ({ w, h, getContext: () => ({ createImageData: (w, h) => ({ data: new Uint8ClampedArray(w * h * 4), w, h }), putImageData: (id) => { ultimo = id; } }) });
const f = new Function('mk', 'TextDecoder', src + '\nreturn {fmtSniff, fmtPSD};')(mk, TextDecoder);
(async () => {
  for (const p of process.argv.slice(3)) {
    const b = fs.readFileSync(p);
    const file = { slice: (a, z) => ({ arrayBuffer: async () => b.buffer.slice(b.byteOffset + a, b.byteOffset + Math.min(z, b.length)) }) };
    const kind = await f.fmtSniff(file);
    const out = { p, kind };
    if (kind === 'psd') {
      ultimo = null; let cv = null;
      try { cv = f.fmtPSD(b.buffer.slice(b.byteOffset, b.byteOffset + b.length)); } catch (e) { cv = null; }
      out.psd = cv ? { w: cv.w, h: cv.h, sha: crypto.createHash('sha256').update(Buffer.from(ultimo.data.buffer)).digest('hex') } : null;
    }
    if (kind === 'gzip') {
      let txt = null;
      try { txt = new TextDecoder('utf-8').decode(new Uint8Array(await new Response(new Blob([b]).stream().pipeThrough(new DecompressionStream('gzip'))).arrayBuffer())); } catch (e) { txt = null; }
      out.svgz = !!(txt && /<svg[\s>]/i.test(txt.slice(0, 4096)));
    }
    console.log(JSON.stringify(out));
  }
})();
