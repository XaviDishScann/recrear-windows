// Comparaciones de píxeles de Recrear en la GPU. Solo enteros: el resultado es el mismo bit a bit en cualquier gráfica
// (AMD, Nvidia, Intel o la emulada) y el mismo que la versión de la CPU del núcleo.
// Cada píxel es un u32 RGBA en el orden de la memoria (byte 0 = rojo).

struct P {
    w: u32,        // ancho de la imagen
    filas: u32,    // filas de salida de este trozo
    wpr: u32,      // palabras de 32 bits por fila en la máscara (ceil(w / 32))
    thr: u32,      // umbral: un píxel falla si el canal que más difiere supera thr
    npal: u32,     // palabras de la máscara en este trozo (filas · wpr), o píxeles en «dif»
    gx: u32,       // invocaciones por fila de la rejilla de lanzamiento (para pasar de 65 535 grupos)
    halo: u32,     // modo 2: filas de más encima del trozo en a y b (0 o 1)
    filas_a: u32,  // modo 2: filas que hay en a y b
}

@group(0) @binding(0) var<storage, read> a: array<u32>;
@group(0) @binding(1) var<storage, read> b: array<u32>;
@group(0) @binding(2) var<storage, read> c: array<u32>;
@group(0) @binding(3) var<storage, read_write> o: array<u32>;
@group(0) @binding(4) var<storage, read_write> cnt: array<atomic<u32>>;
@group(0) @binding(5) var<uniform> p: P;

var<workgroup> wc: atomic<u32>;

fn rgb(x: u32) -> u32 { return x & 0xffffffu; }

// el canal que más difiere (|r1-r2|, |g1-g2|, |b1-b2|)
fn dmax(x: u32, y: u32) -> u32 {
    let r = abs(i32(x & 255u) - i32(y & 255u));
    let g = abs(i32((x >> 8u) & 255u) - i32((y >> 8u) & 255u));
    let bb = abs(i32((x >> 16u) & 255u) - i32((y >> 16u) & 255u));
    return u32(max(max(r, g), bb));
}

fn suma_grupo(li: u32, bits: u32) {
    atomicAdd(&wc, countOneBits(bits));
    workgroupBarrier();
    if (li == 0u) { atomicAdd(&cnt[0], atomicLoad(&wc)); }
}

// Modo 0: a = pintado, b = Original. Bit a 1 si el canal que más difiere > thr (el mapa de fallos de «Precisión máxima»,
// distintos() y la nota). Una invocación por palabra de 32 píxeles de una fila.
@compute @workgroup_size(256)
fn mapa(@builtin(global_invocation_id) g: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    if (li == 0u) { atomicStore(&wc, 0u); }
    workgroupBarrier();
    let wi = g.x + g.y * p.gx;
    var bits = 0u;
    if (wi < p.npal) {
        let y = wi / p.wpr;
        let x0 = (wi % p.wpr) * 32u;
        let n = min(32u, p.w - x0);
        let base = y * p.w + x0;
        for (var j = 0u; j < n; j = j + 1u) {
            if (dmax(a[base + j], b[base + j]) > p.thr) { bits = bits | (1u << j); }
        }
        o[wi] = bits;
    }
    suma_grupo(li, bits);
}

// Modo 1: a = lienzo, c = SVG, b = Original. Bit a 1 si el color de alguno de los dos pintados no es el del Original
// (lo que la corrección exacta tiene que cubrir).
@compute @workgroup_size(256)
fn corregir(@builtin(global_invocation_id) g: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    if (li == 0u) { atomicStore(&wc, 0u); }
    workgroupBarrier();
    let wi = g.x + g.y * p.gx;
    var bits = 0u;
    if (wi < p.npal) {
        let y = wi / p.wpr;
        let x0 = (wi % p.wpr) * 32u;
        let n = min(32u, p.w - x0);
        let base = y * p.w + x0;
        for (var j = 0u; j < n; j = j + 1u) {
            let ori = rgb(b[base + j]);
            if (rgb(a[base + j]) != ori || rgb(c[base + j]) != ori) { bits = bits | (1u << j); }
        }
        o[wi] = bits;
    }
    suma_grupo(li, bits);
}

// Modo 2 (exacta_robusta): a = pintado, b = Original, con p.halo filas de más encima y hasta una debajo. Bit a 1 si el
// píxel difiere del Original o si algún vecino 3 × 3 dentro de la imagen tiene otro color en el pintado.
@compute @workgroup_size(256)
fn vecinos(@builtin(global_invocation_id) g: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    if (li == 0u) { atomicStore(&wc, 0u); }
    workgroupBarrier();
    let wi = g.x + g.y * p.gx;
    var bits = 0u;
    if (wi < p.npal) {
        let yo = wi / p.wpr;
        let x0 = (wi % p.wpr) * 32u;
        let n = min(32u, p.w - x0);
        let ay = yo + p.halo;
        for (var j = 0u; j < n; j = j + 1u) {
            let x = x0 + j;
            let i = ay * p.w + x;
            let cc = rgb(a[i]);
            var malo = cc != rgb(b[i]);
            for (var dy = -1; dy <= 1 && !malo; dy = dy + 1) {
                let yy = i32(ay) + dy;
                if (yy < 0 || yy >= i32(p.filas_a)) { continue; }
                for (var dx = -1; dx <= 1; dx = dx + 1) {
                    let xx = i32(x) + dx;
                    if (xx < 0 || xx >= i32(p.w)) { continue; }
                    if (rgb(a[u32(yy) * p.w + u32(xx)]) != cc) { malo = true; break; }
                }
            }
            if (malo) { bits = bits | (1u << j); }
        }
        o[wi] = bits;
    }
    suma_grupo(li, bits);
}

// La vista «Diferencias» de la app: a = Original, b = recreación. Lo igual se aclara; lo distinto va en rojo
// (229, 36, 59) si el Original es más oscuro y en azul (0, 150, 205) si es más claro. Una invocación por píxel.
@compute @workgroup_size(256)
fn dif(@builtin(global_invocation_id) g: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    if (li == 0u) { atomicStore(&wc, 0u); }
    workgroupBarrier();
    let i = g.x + g.y * p.gx;
    var malo = 0u;
    if (i < p.npal) {
        let ori = a[i];
        let q = b[i];
        let al = q & 0xff000000u;
        if (rgb(ori) == rgb(q)) {
            let r = 255u - ((255u - (q & 255u)) * 3u / 10u);
            let gg = 255u - ((255u - ((q >> 8u) & 255u)) * 3u / 10u);
            let bb = 255u - ((255u - ((q >> 16u) & 255u)) * 3u / 10u);
            o[i] = al | (bb << 16u) | (gg << 8u) | r;
        } else {
            malo = 1u;
            let yo = ((ori & 255u) * 77u + ((ori >> 8u) & 255u) * 150u + ((ori >> 16u) & 255u) * 29u) >> 8u;
            let yq = ((q & 255u) * 77u + ((q >> 8u) & 255u) * 150u + ((q >> 16u) & 255u) * 29u) >> 8u;
            if (yo < yq) { o[i] = al | (59u << 16u) | (36u << 8u) | 229u; } else { o[i] = al | (205u << 16u) | (150u << 8u); }
        }
    }
    suma_grupo(li, malo);
}
