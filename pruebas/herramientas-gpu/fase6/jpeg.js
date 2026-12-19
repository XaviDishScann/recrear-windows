// UTIF.JpegDecoder real: parse + getData(width, height); una línea JSON por archivo.
const fs = require('fs'), crypto = require('crypto');
global.pako = require('/home/claude/web/Recrear/libs/pako.min.js');
const UTIF = require('/home/claude/web/Recrear/libs/UTIF.js');
for (const p of process.argv.slice(2)) {
  const b = fs.readFileSync(p); const a = new Uint8Array(b.buffer.slice(b.byteOffset, b.byteOffset + b.length));
  try { const j = new UTIF.JpegDecoder(); j.parse(a); const d = j.getData(j.width, j.height);
    console.log(JSON.stringify({p, w: j.width, h: j.height, n: d.length, sha: crypto.createHash('sha256').update(Buffer.from(d.buffer, d.byteOffset, d.length)).digest('hex')}));
  } catch (e) { console.log(JSON.stringify({p, err: true, m: String(e && e.message || e).slice(0, 80)})); }
}
