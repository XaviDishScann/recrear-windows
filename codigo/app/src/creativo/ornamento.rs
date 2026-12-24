//! Integración del espirógrafo en el editor. La referencia se conserva en la pila.
use super::{Capa, Contenido, Foto, Taller, ajuste_curva, curva::Curva};
use serde_json::{Value, json};
use std::sync::{Arc, mpsc};

pub(super) struct Pendiente {
    indice: usize,
    descartado: bool,
    cambios: u64,
    documento: u64,
    respuesta: mpsc::Receiver<Result<Resultado, String>>,
}
struct Resultado {
    capa: Capa,
    datos: Value,
    f1: f64,
}
#[derive(Default)]
struct Cuentas {
    original: usize,
    predicho: usize,
    comun: usize,
}
impl Cuentas {
    fn incluir(&mut self, a: bool, b: bool) {
        self.original += usize::from(a);
        self.predicho += usize::from(b);
        self.comun += usize::from(a && b);
    }
    fn f1(&self) -> f64 {
        2. * self.comun as f64 / (self.original + self.predicho).max(1) as f64
    }
    fn json(&self) -> Value {
        json!({"original":self.original,"reconstruccion":self.predicho,"interseccion":self.comun,
        "f1":self.f1(),"iou":self.comun as f64/(self.original+self.predicho-self.comun).max(1) as f64})
    }
}
fn cotejar(tinta: &[u8], foto: &Foto) -> [Cuentas; 2] {
    let w = foto.w;
    let mut trazo = Cuentas::default();
    let mut borde = Cuentas::default();
    let a = |i: usize| tinta[i] >= 128;
    let b = |i: usize| foto.rgba[i * 4 + 3] >= 128;
    for i in 0..tinta.len() {
        let (x, y) = (a(i), b(i));
        if x || y {
            trazo.incluir(x, y);
            let orilla = i < w || i + w >= tinta.len() || i % w == 0 || i % w == w - 1;
            let ea = x && (orilla || !a(i - 1) || !a(i + 1) || !a(i - w) || !a(i + w));
            let eb = y && (orilla || !b(i - 1) || !b(i + 1) || !b(i - w) || !b(i + w));
            borde.incluir(ea, eb);
        }
    }
    [trazo, borde]
}

fn reconstruir(f: &Foto) -> Result<Resultado, String> {
    let modelo = ajuste_curva::ajustar(f)?;
    let mut capa = Capa::nueva(
        "Guilloché",
        Contenido::Curva(modelo.curva),
        f.w as f32,
        f.h as f32,
        f.w,
        f.h,
    );
    // Render real con el mismo rasterizador que usa el editor. Se cuenta la tinta
    // sobrante y la que falta. Los píxeles de fondo no puntúan.
    let pred = capa.fuente(1.)?;
    if (pred.w, pred.h) != (f.w, f.h) {
        return Err("No se pudo medir la curva a tamaño original.".into());
    }
    let [trazo, borde] = cotejar(&modelo.tinta, &pred);
    let f1 = trazo.f1();
    if f1 < 0.78 || borde.f1() < 0.40 {
        return Err(format!(
            "Ajuste insuficiente ({:.1} % de trazo y {:.1} % de borde). Prueba con un solo motivo sobre fondo liso.",
            100. * f1,
            100. * borde.f1()
        ));
    }
    if let Contenido::Curva(ref mut c) = capa.arte {
        c.ajuste_inicial = Some([f1, borde.f1()].map(|x| (x * 10000.).round() as u16));
    }
    let datos = json!({"ancho":f.w,"alto":f.h,"tolerancia_px":0,"umbral_mascara":128,
    "candidatos_refinados":modelo.candidatos, "trazo":trazo.json(),"borde":borde.json()});
    Ok(Resultado { capa, datos, f1 })
}

impl Taller {
    pub(super) fn curva_nueva(&mut self) {
        let (w, h) = (self.obra.w, self.obra.h);
        let c = Curva::nueva(w as f32, h as f32);
        self.agregar(Capa::nueva(
            "Guilloché",
            Contenido::Curva(c),
            w as f32,
            h as f32,
            w,
            h,
        ));
        self.panel_curva();
    }
    fn foto_ornamental(&self) -> Result<Arc<Foto>, String> {
        if self.obra.capas.len() >= 64 {
            return Err("Se alcanzó el límite de 64 capas.".into());
        }
        let c = self
            .obra
            .capas
            .get(self.indice)
            .ok_or("Selecciona una imagen.")?;
        if c.fija {
            return Err("Desbloquea la capa de referencia.".into());
        }
        match &c.arte {
            Contenido::Foto(f) => Ok(f.clone()),
            _ => Err("Selecciona una imagen con una curva aislada.".into()),
        }
    }
    fn aplicar_ajuste(&mut self, mut r: Resultado) -> Result<Value, String> {
        let i = self.indice;
        let n = self.obra.capas.len();
        let _ = self.foto_ornamental()?;
        let origen = &self.obra.capas[i];
        r.capa.geo = origen.geo.clone();
        r.capa.fx = origen.fx.clone();
        r.capa.visible = origen.visible;
        r.capa.pincel = origen.pincel.clone();
        self.agregar(r.capa);
        if self.obra.capas.len() != n + 1 {
            return Err(self.nota.clone());
        }
        self.obra.capas[i].visible = false;
        self.obra.capas[i + 1..].rotate_right(1);
        self.seleccionar(i + 1);
        self.panel_curva();
        self.nota = format!(
            "Ajuste del trazo · {:.2} %. Referencia oculta en Capas.",
            r.f1 * 100.
        );
        Ok(r.datos)
    }
    pub(crate) fn ajustar_curva(&mut self) -> Result<Value, String> {
        let f = self.foto_ornamental()?;
        let resultado = reconstruir(&f)?;
        let (prev, i) = (self.obra.clone(), self.indice);
        let datos = self.aplicar_ajuste(resultado)?;
        self.editando = false;
        self.registrar(prev, i, false);
        Ok(datos)
    }
    pub(super) fn solicitar_ajuste(&mut self, ctx: &egui::Context) {
        if self.ajuste.is_some() {
            return;
        }
        let f = match self.foto_ornamental() {
            Ok(f) => f,
            Err(e) => {
                self.nota = e;
                return;
            }
        };
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        let hilo = std::thread::Builder::new()
            .name("ornamento".into())
            .spawn(move || {
                let _ = tx.send(reconstruir(&f));
                ctx.request_repaint();
            });
        if hilo.is_err() {
            self.nota = "No se pudo iniciar el ajuste.".into();
            return;
        }
        self.ajuste = Some(Pendiente {
            indice: self.indice,
            descartado: false,
            documento: self.documento,
            cambios: self.cambios,
            respuesta: rx,
        });
        self.nota = "Buscando una ecuación para el trazo…".into();
    }
    pub(super) fn recibir_ajuste(&mut self) {
        let Some(mut p) = self.ajuste.take() else {
            return;
        };
        if (self.documento, self.cambios, self.indice) != (p.documento, p.cambios, p.indice) {
            p.descartado = true;
        }
        match p.respuesta.try_recv() {
            Ok(_) if p.descartado => {
                self.nota = "Ajuste descartado porque cambió la edición o la selección.".into();
            }
            Ok(r) => {
                self.editando = false;
                if let Err(e) = r.and_then(|r| self.aplicar_ajuste(r)) {
                    self.nota = e
                }
            }
            Err(mpsc::TryRecvError::Empty) => self.ajuste = Some(p),
            Err(mpsc::TryRecvError::Disconnected) => {
                self.nota = "No se pudo completar el ajuste.".into()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_puntua_el_fondo_y_no_hay_margen() {
        let mut t = vec![0; 100];
        t[42] = 255;
        t[43] = 255;
        let mut f = Foto {
            w: 10,
            h: 10,
            rgba: vec![0; 400],
        };
        f.rgba[43 * 4 + 3] = 255;
        f.rgba[44 * 4 + 3] = 255;
        for n in cotejar(&t, &f) {
            assert_eq!(n.f1(), 0.5);
            assert_eq!(n.comun, 1)
        }
    }
    #[test]
    fn motivo_editable_sin_foto() {
        let mut t = Taller::nuevo(640, 480).unwrap();
        t.curva_nueva();
        t.obra.validar().unwrap();
        assert!(matches!(t.obra.capas[0].arte, Contenido::Curva(_)));
        assert!(t.foto_ornamental().is_err());
        let svg = t.obra.svg().unwrap();
        assert!(svg.contains("<path") && !svg.contains("<image"));
    }
}
