const pako = require('/home/claude/web/Recrear/libs/pako.min.js');
const zlib = require('zlib');
const raw = Buffer.from('hola hola hola hola mundo '.repeat(50));
const z = zlib.deflateSync(raw), g = zlib.gzipSync(raw), r = zlib.deflateRawSync(raw);
const t = (n, b) => { try { const o = pako.inflate(new Uint8Array(b)); console.log(n, 'ok', o.length); } catch (e) { console.log(n, 'throw', String(e).slice(0, 60)); } };
t('zlib', z); t('gzip', g); t('raw', r); t('zlib_trunc', z.slice(0, z.length - 10)); t('zlib_nocrc', z.slice(0, z.length - 4)); t('zlib_junk', Buffer.concat([z, Buffer.from('junkjunk')])); t('zlib_badadler', Buffer.concat([z.slice(0, -4), Buffer.from([0, 0, 0, 0])])); t('empty', Buffer.alloc(0)); t('zlib2', Buffer.concat([z, z]));
