//! Depuración opcional para una figura binaria con objeto principal. El área interna se respeta.
//! Se penalizan los fragmentos de primer plano con poco apoyo de borde respecto al más fuerte.
pub(crate) fn filtrar(m: &mut [u32], im: &[u8], w: usize, h: usize) {
    if w.checked_mul(h) != Some(m.len())
        || m.len() > 24_000_000
        || im.len() != 4 * m.len()
        || m.is_empty()
        || m.iter().any(|&v| v > 1)
    {
        return;
    }
    let color = |im: &[u8], i: usize| [im[4 * i], im[4 * i + 1], im[4 * i + 2]];
    let dif = |a: [u8; 3], b: [u8; 3]| {
        let d = [0, 1, 2].map(|k| a[k].abs_diff(b[k]) as u32);
        d[0] + d[1] + d[2] + *d.iter().max().unwrap()
    };
    let mut score = vec![-1.; w * h];
    let mut q = Vec::new();
    let mut max = 0f32;
    for i in 0..m.len() {
        if score[i] != -1. || m[i] == 0 {
            continue;
        }
        q.clear();
        q.push(i as u32);
        score[i] = -2.;
        let mut pos = 0;
        let mut bordes = 0;
        let mut apoyo = 0f32;
        while pos < q.len() {
            let j = q[pos] as usize;
            pos += 1;
            let x = j % w;
            let y = j / w;
            for v in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                for u in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                    let z = v * w + u;
                    if m[z] == 1 && score[z] == -1. {
                        q.push(z as u32);
                        score[z] = -2.;
                    }
                    if m[z] == 0 && (v == y || u == x) {
                        bordes += 1;
                        let salto = dif(color(im, j), color(im, z)) as f32 / 4.;
                        let distancia = ((x as f32 / w as f32 - 0.5).powi(2)
                            + (y as f32 / h as f32 - 0.5).powi(2))
                        .sqrt();
                        apoyo += salto / (salto + 30.) * (1.05 - distancia);
                    }
                }
            }
        }
        let merito = (apoyo / (bordes.max(1) as f32)).max(0.) * (bordes as f32).powf(0.2);
        max = max.max(merito);
        for &v in &q {
            score[v as usize] = merito;
        }
    }
    if max > 0. {
        for (id, v) in m.iter_mut().zip(score) {
            if *id == 1 && v < max * 0.25 {
                *id = 0;
            }
        }
    }
}
