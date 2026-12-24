//! Límites previstos para la revisión. Son independientes del mapa de píxeles
//! distintos y de los rectángulos con margen que se usan para repintar.
use super::{CAPA_OCULTA, Caja, Estudio, Pieza, Ref, T, ed, esquinas, extremos};

type Limites = [f64; 4];

fn centro([x, y, w, h]: Limites) -> (f64, f64) {
    (x + w / 2., y + h / 2.)
}

fn pieza(p: &Pieza, t: T) -> Limites {
    let piv = centro(p.bb);
    if p.runs.is_none() && t.rot % 90. != 0. {
        if let Some(b) = extremos::rotada(&p.paths, piv, &t) {
            return b;
        }
    }
    esquinas(p.bb, piv, &t, 0.)
}

fn auxiliar(p: &Pieza) -> bool {
    p.exacta || p.fondo.is_some() || p.doc_cover.is_some()
}

impl Estudio {
    /// Rectángulos [x0, y0, x1, y1] en coordenadas de imagen, sin redondear.
    /// Cada objeto conserva por separado su origen y su destino. Deshacer,
    /// rehacer y cancelar se reflejan comparando la escena con la de apertura.
    pub fn zonas_editadas(&self) -> Vec<Limites> {
        let Some(base) = self.inicio.as_ref() else {
            return vec![];
        };
        let mut zonas = Vec::new();
        let mut incluir = |b: Limites| {
            if b.iter().any(|v| !v.is_finite()) {
                return;
            }
            let [x, y, r, s] = b;
            let b = [x.max(0.), y.max(0.), r.min(self.sc.w), s.min(self.sc.h)];
            if b[0] < b[2] && b[1] < b[3] && zonas.last() != Some(&b) {
                zonas.push(b);
            }
        };
        // Los índices son los de Ref. La edición añade al final y marca las
        // bajas con del. Restaurar una foto recupera orden y longitud.
        for i in 0..base.cajas.len().max(self.sc.cajas.len()) {
            let antes = base.cajas.get(i).map(|c| c.as_ref());
            let ahora = self.sc.cajas.get(i);
            if let (Some(a), Some(b)) = (antes, ahora)
                && a.doc_clean == b.doc_clean
                && a.layer == b.layer
                && a.z == b.z
                && a.bb == b.bb
                && a.sig() == b.sig()
            {
                continue;
            }
            for c in antes.into_iter().chain(ahora) {
                if !c.del && c.segs.iter().any(|s| !s.trim().is_empty()) {
                    self.limites_texto(c, &mut incluir);
                }
            }
        }
        for i in 0..base.piezas.len().max(self.sc.piezas.len()) {
            let antes = base.piezas.get(i).map(|p| p.as_ref());
            let ahora = self.sc.piezas.get(i);
            if antes.is_some_and(auxiliar) || ahora.is_some_and(auxiliar) {
                continue;
            }
            if let (Some(a), Some(b)) = (antes, ahora) {
                // Al editar una línea se ocultan las letras del OCR y pueden
                // retirarse huecos de un fondo vectorial de toda la página.
                // Esos cambios internos jamás autorizan el área de ese fondo.
                if b.doc_of.is_some() && b.layer == CAPA_OCULTA && b.doc_layer.is_some() {
                    continue;
                }
                if a.del == b.del
                    && a.layer == b.layer
                    && a.z == b.z
                    && a.fill == b.fill
                    && base.tr.get(&a.id).copied().unwrap_or_default()
                        == self.t_de(i).copied().unwrap_or_default()
                    && (a.bb == b.bb || a.paths.len() > b.paths.len())
                {
                    continue;
                }
            }
            if let Some(a) = antes.filter(|p| !p.del && p.layer != CAPA_OCULTA) {
                incluir(pieza(a, base.tr.get(&a.id).copied().unwrap_or_default()));
            }
            if ahora.is_some_and(|p| !p.del && p.layer != CAPA_OCULTA) {
                incluir(self.caja_justa(Ref::P(i)));
            }
        }
        zonas
    }

    fn limites_texto(&self, e: &Caja, incluir: &mut impl FnMut(Limites)) {
        let mut t = T::default();
        if let Some(g) = &e.t {
            t.dx = g.dx;
            t.dy = g.dy;
            t.rot = g.rot;
        }
        // Antes de editar, la tinta es la leída en el original. Cada línea
        // tiene su propio centro, ancho, alto y ángulo en radianes.
        if e.doc_clean && !e.doc_geo.is_empty() {
            for geo in &e.doc_geo {
                let [x, y, w, h, angulo] = geo.p;
                t.rot = angulo.to_degrees();
                incluir(esquinas([x - w / 2., y - h / 2., w, h], (x, y), &t, 0.));
            }
            return;
        }
        // Medir la tinta de cada tramo después del giro. El ancho reservado
        // para una caja de párrafo puede exceder mucho al texto escrito.
        if let Some(cat) = self.cat.as_ref().map(|f| f.cat())
            && let Some(cara) = ed::cara_caja(cat, e)
        {
            let m = ed::matriz_caja(e);
            for l in ed::maquetar(e, cat).lines {
                for r in l.runs {
                    if r.t.trim().is_empty() {
                        continue;
                    }
                    let p = cara.trazo_ws(&r.t, r.size, r.tr, r.ws, r.x, l.y - r.shift);
                    let b = p.with_transform(&m).compute_tight_bounds();
                    incluir([b.left as f64, b.top as f64, b.right as f64, b.bottom as f64]);
                }
            }
        } else {
            incluir(esquinas(e.bb, centro(e.bb), &t, 0.));
        }
    }
}
