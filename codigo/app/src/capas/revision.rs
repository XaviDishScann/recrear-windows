//! Vista previa sobre una copia que comparte los datos de las capas intactas.
//! El color del resaltado solo se calcula en la interfaz.
use super::{Capa, MAX_CAJAS, Plano};
mod local;

#[cfg(test)]
mod pruebas;

pub(crate) struct Propuesta {
    pub plano: Plano,
    pub seleccion: usize,
    pub cambios: Vec<u8>,
    pub cuenta: [usize; 2],
    /// Muestras de las ventanas locales, incluido el halo de contexto.
    pub(crate) area_calculada: usize,
}

impl Plano {
    pub(crate) fn proponer_corte(
        mut self,
        activa: usize,
        puntos: &[[i32; 3]],
        poligono: bool,
        afinar: bool,
    ) -> Result<Propuesta, String> {
        let area_calculada = self.capas.get(activa).map_or(0, |c| c.w * c.h);
        self.cortar_con_ajuste(activa, puntos, poligono, afinar)?;
        let seleccion = activa + 1;
        let mut cambios = self.propietarios(Some(seleccion));
        let mut cuenta = [0, 0];
        for v in &mut cambios {
            *v = u8::from(*v != 0);
            cuenta[0] += *v as usize;
        }
        Ok(Propuesta {
            plano: self,
            seleccion,
            cambios,
            cuenta,
            area_calculada,
        })
    }

    /// Una pincelada puede devolver muestras de la otra capa a la activa
    /// o transferirlas en sentido inverso. La última guía en cada píxel manda.
    pub(crate) fn proponer_revision(
        mut self,
        activa: usize,
        otra: usize,
        puntos: &[[i32; 3]],
        radio: usize,
        afinar: bool,
    ) -> Result<Propuesta, String> {
        if activa == otra || activa >= self.capas.len() || otra >= self.capas.len() {
            return Err("Elige dos capas distintas.".into());
        }
        let a = &self.capas[activa];
        let b = &self.capas[otra];
        if !a.visible
            || !b.visible
            || a.opacidad == 0
            || a.opacidad != b.opacidad
            || a.tinta != b.tinta
        {
            return Err("Usa dos capas visibles con la misma opacidad y la misma tinta.".into());
        }
        let mut px = vec![0; self.w * self.h * 4];
        let mut inicial = vec![0; self.w * self.h];
        for (k, c) in [(1, a), (0, b)] {
            let [x, y] = c.posicion;
            if x < 0 || y < 0 || x as usize + c.w > self.w || y as usize + c.h > self.h {
                return Err("Las dos capas deben estar dentro del lienzo.".into());
            }
            for (j, p) in c
                .pixeles
                .chunks_exact(4)
                .enumerate()
                .filter(|(_, p)| p[3] != 0)
            {
                let i = (j / c.w + y as usize) * self.w + x as usize + j % c.w;
                if px[4 * i + 3] != 0 {
                    return Err(
                        "Estas capas se superponen. Elige dos recortes sin solapamiento.".into(),
                    );
                }
                px[4 * i..4 * i + 4].copy_from_slice(p);
                inicial[i] = k;
            }
        }
        let mut mascara = inicial;
        let local::Reparto {
            cambios: destino,
            cuenta,
            area: area_calculada,
        } = local::aplicar(&px, self.w, self.h, &mut mascara, puntos, radio, afinar)?;
        if cuenta == [0, 0] {
            return Err("Las marcas ya coinciden con el reparto de estas capas.".into());
        }
        let union = Capa {
            w: self.w,
            h: self.h,
            posicion: [0, 0],
            pixeles: px.into(),
            area: a.area + b.area,
            ..a.clone()
        };
        let (mut otra_nueva, activa_nueva) = union.partir(&mascara)?;
        otra_nueva.nombre = b.nombre.clone();
        let usadas: usize = self
            .capas
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != activa && *i != otra)
            .map(|(_, c)| c.w * c.h)
            .sum();
        if usadas + otra_nueva.w * otra_nueva.h + activa_nueva.w * activa_nueva.h > MAX_CAJAS {
            return Err("La corrección excede la memoria permitida para las capas.".into());
        }
        drop(union);
        drop(mascara);
        let antes = self.componer(None);
        self.capas[activa] = activa_nueva;
        self.capas[otra] = otra_nueva;
        if antes != self.componer(None) {
            return Err("Se descartó la corrección porque alteraba el aspecto del lienzo.".into());
        }
        Ok(Propuesta {
            plano: self,
            seleccion: activa,
            cambios: destino,
            cuenta,
            area_calculada,
        })
    }
}
