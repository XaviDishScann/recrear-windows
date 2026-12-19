// tiffOpen de la app con UTIF.js y pako de verdad: la página más grande, a RGBA y sobre blanco (Uint8ClampedArray).
const fs = require('fs'), crypto = require('crypto');
global.pako = require('/home/claude/web/Recrear/libs/pako.min.js');
const UTIF = require('/home/claude/web/Recrear/libs/UTIF.js');
for (const p of process.argv.slice(2)) {
  const out = { p };
  try {
    const b = fs.readFileSync(p); const buf = b.buffer.slice(b.byteOffset, b.byteOffset + b.length);
    const U = UTIF, ifds = U.decode(buf);
    const dim = f => (f.t256 ? f.t256[0] : 0) * (f.t257 ? f.t257[0] : 0);
    let best = null; for (const f of ifds) if (dim(f) && (!best || dim(f) > dim(best))) best = f;
    if (!best) throw new Error('tiff');
    U.decodeImage(buf, best, ifds);
    const w = best.width, h = best.height, rgba = U.toRGBA8(best);
    if (!(w >= 1 && h >= 1) || w % 1 || h % 1 || w > 32767 || h > 32767 || w * h > 268435456) throw new Error('lienzo');
    const o = new Uint8ClampedArray(w * h * 4);
    for (let i = 0, k = 0; i < w * h * 4; i += 4, k += 4) { const a = rgba[k + 3] / 255; o[i] = rgba[k] * a + 255 * (1 - a); o[i + 1] = rgba[k + 1] * a + 255 * (1 - a); o[i + 2] = rgba[k + 2] * a + 255 * (1 - a); o[i + 3] = 255; }
    out.tiff = { w, h, sha: crypto.createHash('sha256').update(Buffer.from(o.buffer)).digest('hex') };
  } catch (e) { out.tiff = 'fallo:' + String(e.message || e).slice(0, 40); }
  console.log(JSON.stringify(out));
}
