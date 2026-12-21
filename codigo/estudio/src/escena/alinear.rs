//! Alineación con las cajas transformadas de la escena, sin el margen de repintado.
use super::{Estudio, Ref, une};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Alinear {
    Izquierda,
    CentroH,
    Derecha,
    Arriba,
    CentroV,
    Abajo,
    /// Deja el mismo hueco entre bordes consecutivos.
    RepartirH,
    RepartirV,
    /// Deja la misma distancia entre centros consecutivos.
    CentrosH,
    CentrosV,
}

impl Alinear {
    fn eje(self) -> usize {
        match self {
            Self::Izquierda | Self::CentroH | Self::Derecha | Self::RepartirH | Self::CentrosH => 0,
            _ => 1,
        }
    }
    fn ancla(self, b: [f64; 4]) -> Option<f64> {
        let a = self.eje();
        match self {
            Self::Izquierda | Self::Arriba => Some(b[a]),
            Self::CentroH | Self::CentroV => Some((b[a] + b[a + 2]) / 2.0),
            Self::Derecha | Self::Abajo => Some(b[a + 2]),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Unidad<'a> {
    Objeto(Ref),
    Zona(&'a str),
}

impl Estudio {
    fn unidad(&self, r: Ref) -> Unidad<'_> {
        if let Ref::P(i) = r {
            if let Some(t) = self.sc.piezas[i].fondo.as_deref().filter(|t| t.starts_with("zona:")) {
                return Unidad::Zona(t);
            }
        }
        Unidad::Objeto(r)
    }

    /// Una zona borrada puede tener cientos de piezas, pero se mueve como un solo objeto.
    pub fn unidades_seleccionadas(&self) -> usize {
        self.sel.iter().map(|&r| self.unidad(r)).collect::<HashSet<_>>().len()
    }

    /// Alinea la selección como bloque respecto a la página. No cambia las distancias internas.
    pub fn alinear_lienzo(&mut self, como: Alinear) -> bool {
        let Some(destino) = como.ancla([0.0, 0.0, self.sc.w, self.sc.h]) else { return false };
        self.terminar_texto();
        let Some([x, y, w, h]) = self.caja_sel() else { return false };
        let d = destino - como.ancla([x, y, x + w, y + h]).unwrap();
        self.trasladar(como.eje(), self.sel.iter().map(|&r| (r, d)).collect())
    }

    /// Alinea objetos entre sí. Al repartir se mantienen fijos los extremos por centro,
    /// incluso si una pieza grande se extiende más allá de otra. Un único paso de deshacer.
    pub fn alinear(&mut self, como: Alinear) -> bool {
        self.terminar_texto();
        let mut indices = HashMap::new();
        let mut grupos: Vec<Vec<Ref>> = Vec::new();
        for &r in &self.sel {
            let i = *indices.entry(self.unidad(r)).or_insert_with(|| {
                grupos.push(Vec::new());
                grupos.len() - 1
            });
            grupos[i].push(r);
        }
        let n = grupos.len();
        if n < 2 {
            return false;
        }
        let cajas: Vec<_> = grupos
            .iter()
            .map(|g| g.iter().map(|&r| self.caja_justa(r)).reduce(|a, b| une(Some(a), b)).unwrap())
            .collect();
        let a = como.eje();
        let b = a + 2;
        let total = cajas.iter().copied().reduce(|u, v| une(Some(u), v)).unwrap();
        let mut d = vec![0.0; n];
        if let Some(destino) = como.ancla(total) {
            for (i, &c) in cajas.iter().enumerate() {
                d[i] = destino - como.ancla(c).unwrap();
            }
        } else {
            if n < 3 {
                return false;
            }
            let centro = |i: usize| (cajas[i][a] + cajas[i][b]) / 2.0;
            let mut orden: Vec<_> = (0..n).collect();
            orden.sort_by(|&p, &q| centro(p).total_cmp(&centro(q)).then(grupos[p][0].cmp(&grupos[q][0])));
            let (primero, ultimo) = (orden[0], orden[n - 1]);
            let intervalos = (n - 1) as f64;
            let interiores = &orden[1..n - 1];
            if matches!(como, Alinear::CentrosH | Alinear::CentrosV) {
                let paso = (centro(ultimo) - centro(primero)) / intervalos;
                for (k, &i) in interiores.iter().enumerate() {
                    d[i] = centro(primero) + paso * (k + 1) as f64 - centro(i);
                }
            } else {
                let ocupado: f64 = interiores.iter().map(|&i| cajas[i][b] - cajas[i][a]).sum();
                let hueco = (cajas[ultimo][a] - cajas[primero][b] - ocupado) / intervalos;
                let mut x = cajas[primero][b];
                for &i in interiores {
                    d[i] = x + hueco - cajas[i][a];
                    x += hueco + cajas[i][b] - cajas[i][a];
                }
            }
        }
        let cambios = grupos.into_iter().zip(d).flat_map(|(g, delta)| g.into_iter().map(move |r| (r, delta)));
        self.trasladar(a, cambios.collect())
    }

    fn trasladar(&mut self, eje: usize, mut cambios: Vec<(Ref, f64)>) -> bool {
        cambios.retain(|(_, d)| d.abs() > 1e-9);
        if cambios.is_empty() {
            return false;
        }
        self.guardar();
        for (r, delta) in cambios {
            let (x, y) = self.desplazado(r);
            let mut p = [x, y];
            p[eje] += delta;
            self.poner_desplazado(r, p[0], p[1]);
            if let Ref::C(i) = r {
                self.hornear(i);
            }
        }
        true
    }
}
