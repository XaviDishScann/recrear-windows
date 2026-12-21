//! Fase 5: las comparaciones de píxeles de Recrear en la GPU (wgpu: Direct3D 12 o Vulkan en Windows).
//!
//! Solo entra lo que el plan pone en la GPU: comparar y contar píxeles en enteros (el mapa de fallos de «Precisión
//! máxima», los píxeles distintos, la nota, la máscara de la corrección exacta y la vista «Diferencias»). Son cuentas
//! de enteros sin redondeo, así que el resultado es el mismo bit a bit en cualquier gráfica y el mismo que en la CPU.
//! Lo que usa decimales (el núcleo, el pintado con Skia, el relleno del fondo) se queda en la CPU.
//!
//! Seguridad: `Gpu::nueva` compara GPU y CPU en imágenes de prueba antes de dar la GPU por buena; si una sola cifra no
//! coincide, devuelve None y todo sigue en la CPU. Sin gráfica compatible, también CPU. RECREAR_SIN_GPU=1 la apaga.
use rayon::prelude::*;
use std::sync::Mutex;
use wgpu::util::DeviceExt;

pub mod cpu;
pub mod enchufe;
mod mascara;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct P { w: u32, filas: u32, wpr: u32, thr: u32, npal: u32, gx: u32, halo: u32, filas_a: u32 }

const GRUPO: u32 = 256;

pub struct Gpu {
    dev: wgpu::Device,
    q: wgpu::Queue,
    bgl: wgpu::BindGroupLayout,
    p_mapa: wgpu::ComputePipeline,
    p_corregir: wgpu::ComputePipeline,
    p_vecinos: wgpu::ComputePipeline,
    p_dif: wgpu::ComputePipeline,
    /// bytes máximos de un búfer enlazado (límite de la gráfica, con tope de 256 MiB por trozo)
    max_bytes: u64,
    pub nombre: String,
    pub backend: String,
    pub tipo: String,
    /// una sola cola de trabajo a la vez: las llamadas desde varios hilos esperan su turno
    turno: Mutex<()>,
}

/// El Original ya subido a la GPU, por trozos de filas: se sube una vez y sirve para todas las comparaciones.
pub struct Original { pub w: usize, pub h: usize, trozos: Vec<(usize, usize, wgpu::Buffer)> }

/// Una máscara de bits: 1 bit por píxel, filas de `wpr` palabras de 32 bits (el bit j de la palabra k de la fila y es el
/// píxel x = 32·k + j).
pub struct Mascara { pub w: usize, pub h: usize, pub wpr: usize, pub bits: Vec<u32>, pub cuenta: usize }
impl Mascara {
    #[inline] pub fn get(&self, x: usize, y: usize) -> bool { self.bits[y * self.wpr + x / 32] >> (x % 32) & 1 == 1 }
    /// Un u8 por píxel (0 o 1), como el mapa `m` de «Precisión máxima».
    pub fn bytes(&self) -> Vec<u8> {
        let (w, wpr) = (self.w, self.wpr);
        let mut m = vec![0u8; self.w * self.h];
        if w == 0 { return m; }
        m.par_chunks_mut(w).enumerate().for_each(|(y, f)| { let fila = &self.bits[y * wpr..(y + 1) * wpr]; mascara::expandir(f, fila); });
        m
    }
}

impl Gpu {
    /// La gráfica más potente que haya, comprobada contra la CPU. None si no hay, si falla o si no da lo mismo.
    pub fn nueva() -> Option<Gpu> { Self::validada(true) }

    fn validada(permitir_software: bool) -> Option<Gpu> {
        if std::env::var_os("RECREAR_SIN_GPU").is_some_and(|v| v != "0") { return None; }
        let g = Self::sin_comprobar()?;
        if (!permitir_software && g.tipo == "Cpu") || !g.autoprueba() { return None; }
        Some(g)
    }

    /// Sin la comprobación de arranque (para las pruebas, que comparan todo el corpus).
    pub fn sin_comprobar() -> Option<Gpu> {
        let inst = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY), ..wgpu::InstanceDescriptor::new_without_display_handle() });
        let ad = pollster::block_on(inst.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, force_fallback_adapter: false, compatible_surface: None, apply_limit_buckets: false })).ok()?;
        let info = ad.get_info();
        let lim = ad.limits();
        if lim.max_storage_buffers_per_shader_stage < 5 { return None; }
        let mut req = wgpu::Limits::downlevel_defaults();
        req.max_storage_buffer_binding_size = lim.max_storage_buffer_binding_size;
        req.max_buffer_size = lim.max_buffer_size;
        req.max_storage_buffers_per_shader_stage = 5;
        req.max_compute_workgroups_per_dimension = lim.max_compute_workgroups_per_dimension.min(65535);
        let (dev, q) = pollster::block_on(ad.request_device(&wgpu::DeviceDescriptor { label: Some("recrear-gpu"), required_features: wgpu::Features::empty(), required_limits: req, ..Default::default() })).ok()?;
        let sm = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("comparar"), source: wgpu::ShaderSource::Wgsl(include_str!("comparar.wgsl").into()) });
        let ent = |b: u32, ro: bool| wgpu::BindGroupLayoutEntry { binding: b, visibility: wgpu::ShaderStages::COMPUTE, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: ro }, has_dynamic_offset: false, min_binding_size: None }, count: None };
        let bgl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[ent(0, true), ent(1, true), ent(2, true), ent(3, false), ent(4, false),
            wgpu::BindGroupLayoutEntry { binding: 5, visibility: wgpu::ShaderStages::COMPUTE, ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }, count: None }] });
        let pl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], immediate_size: 0 });
        let tubo = |e: &str| dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: Some(e), layout: Some(&pl), module: &sm, entry_point: Some(e), compilation_options: Default::default(), cache: None });
        let (p_mapa, p_corregir, p_vecinos, p_dif) = (tubo("mapa"), tubo("corregir"), tubo("vecinos"), tubo("dif"));
        let max_bytes = (lim.max_storage_buffer_binding_size as u64).min(lim.max_buffer_size).min(256 << 20) & !255;
        let tope = std::env::var("RECREAR_GPU_TROZO_KB").ok().and_then(|v| v.parse::<u64>().ok()).map(|k| (k << 10).max(1024)).unwrap_or(u64::MAX);
        Some(Gpu { dev, q, bgl, p_mapa, p_corregir, p_vecinos, p_dif, max_bytes: max_bytes.min(tope), nombre: info.name.clone(), backend: format!("{:?}", info.backend), tipo: format!("{:?}", info.device_type), turno: Mutex::new(()) })
    }

    pub fn describe(&self) -> String { format!("{} ({}, {})", self.nombre, self.backend, self.tipo) }

    /// Filas por trozo para una imagen de ancho w (deja sitio a una fila de más arriba y abajo para «vecinos»).
    fn filas_trozo(&self, w: usize) -> usize { ((self.max_bytes as usize / (w.max(1) * 4)).saturating_sub(2)).max(1) }
    fn trozos(&self, w: usize, h: usize) -> Vec<(usize, usize)> { let f = self.filas_trozo(w); (0..h).step_by(f).map(|y| (y, (y + f).min(h))).collect() }

    fn sube(&self, datos: &[u8]) -> wgpu::Buffer {
        // wgpu no deja enlazar un búfer de 0 bytes
        if datos.is_empty() { return self.vacio(); }
        self.dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: datos, usage: wgpu::BufferUsages::STORAGE })
    }
    fn vacio(&self) -> wgpu::Buffer { self.dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: 4, usage: wgpu::BufferUsages::STORAGE, mapped_at_creation: false }) }

    pub fn subir(&self, rgba: &[u8], w: usize, h: usize) -> Original {
        assert_eq!(rgba.len(), w * h * 4);
        let trozos = self.trozos(w, h).into_iter().map(|(y0, y1)| (y0, y1, self.sube(&rgba[y0 * w * 4..y1 * w * 4]))).collect();
        Original { w, h, trozos }
    }

    /// Lanza una tubería sobre un trozo y devuelve (salida, cuenta). `pal`: palabras de salida.
    fn lanzar(&self, tubo: &wgpu::ComputePipeline, a: &wgpu::Buffer, b: &wgpu::Buffer, c: &wgpu::Buffer, mut p: P, pal: usize, leer_salida: bool) -> (Vec<u32>, u32) {
        let _t = self.turno.lock().unwrap();
        let grupos = (pal as u64).div_ceil(GRUPO as u64).max(1);
        let maxd = 65535u64;
        let (gx_grupos, gy) = if grupos <= maxd { (grupos, 1) } else { (maxd, grupos.div_ceil(maxd)) };
        p.gx = (gx_grupos * GRUPO as u64) as u32;
        let o_bytes = (pal.max(1) * 4) as u64;
        let o = self.dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: o_bytes, usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC, mapped_at_creation: false });
        let cnt = self.dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: &[0u8; 16], usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC });
        let pu = self.dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::bytes_of(&p), usage: wgpu::BufferUsages::UNIFORM });
        let bg = self.dev.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.bgl, entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: a.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: b.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: c.as_entire_binding() }, wgpu::BindGroupEntry { binding: 3, resource: o.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 4, resource: cnt.as_entire_binding() }, wgpu::BindGroupEntry { binding: 5, resource: pu.as_entire_binding() }] });
        let rd_o = if leer_salida { Some(self.dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: o_bytes, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })) } else { None };
        let rd_c = self.dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: 16, usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let mut enc = self.dev.create_command_encoder(&Default::default());
        { let mut cp = enc.begin_compute_pass(&Default::default()); cp.set_pipeline(tubo); cp.set_bind_group(0, &bg, &[]); cp.dispatch_workgroups(gx_grupos as u32, gy as u32, 1); }
        if let Some(r) = &rd_o { enc.copy_buffer_to_buffer(&o, 0, r, 0, o_bytes); }
        enc.copy_buffer_to_buffer(&cnt, 0, &rd_c, 0, 16);
        self.q.submit([enc.finish()]);
        if let Some(r) = &rd_o { r.map_async(wgpu::MapMode::Read, .., |_| {}); }
        rd_c.map_async(wgpu::MapMode::Read, .., |_| {});
        self.dev.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).expect("GPU");
        let cuenta = u32::from_le_bytes(rd_c.get_mapped_range(..).expect("GPU")[0..4].try_into().unwrap());
        let salida = match &rd_o { Some(r) => { let v: Vec<u32> = bytemuck::cast_slice(&r.get_mapped_range(..).expect("GPU")[..pal * 4]).to_vec(); r.unmap(); v } None => Vec::new() };
        rd_c.unmap();
        (salida, cuenta)
    }

    fn mascara_modo(&self, ori: &Original, px: &[u8], otro: Option<&[u8]>, thr: u32, leer: bool) -> Mascara {
        let (w, h) = (ori.w, ori.h); assert_eq!(px.len(), w * h * 4);
        let wpr = w.div_ceil(32);
        let mut bits = if leer { vec![0u32; wpr * h] } else { Vec::new() };
        let mut cuenta = 0usize;
        let vacio = self.vacio();
        for (y0, y1, b) in &ori.trozos {
            let (y0, y1) = (*y0, *y1);
            let a = self.sube(&px[y0 * w * 4..y1 * w * 4]);
            let c = otro.map(|o| self.sube(&o[y0 * w * 4..y1 * w * 4]));
            let pal = (y1 - y0) * wpr;
            let p = P { w: w as u32, filas: (y1 - y0) as u32, wpr: wpr as u32, thr, npal: pal as u32, gx: 0, halo: 0, filas_a: (y1 - y0) as u32 };
            let tubo = if otro.is_some() { &self.p_corregir } else { &self.p_mapa };
            let (s, n) = self.lanzar(tubo, &a, b, c.as_ref().unwrap_or(&vacio), p, pal, leer);
            cuenta += n as usize;
            if leer { bits[y0 * wpr..y1 * wpr].copy_from_slice(&s); }
        }
        Mascara { w, h, wpr, bits, cuenta }
    }

    /// El mapa de fallos (canal que más difiere > thr), con su cuenta.
    pub fn mapa(&self, ori: &Original, px: &[u8], thr: u32) -> Mascara { self.mascara_modo(ori, px, None, thr, true) }
    /// Solo la cuenta de píxeles con canal que más difiere > thr (no baja la máscara).
    pub fn distintos(&self, ori: &Original, px: &[u8], thr: u32) -> usize { self.mascara_modo(ori, px, None, thr, false).cuenta }
    /// Lo que la corrección exacta cubre: el lienzo o el SVG no tienen el color del Original.
    pub fn corregir(&self, ori: &Original, lienzo: &[u8], svg: &[u8]) -> Mascara { self.mascara_modo(ori, lienzo, Some(svg), 0, true) }

    /// exacta_robusta: difiere del Original o algún vecino 3 × 3 tiene otro color en el pintado.
    pub fn vecinos(&self, base: &[u8], original: &[u8], w: usize, h: usize) -> Mascara {
        let wpr = w.div_ceil(32); let mut bits = vec![0u32; wpr * h]; let mut cuenta = 0usize; let vacio = self.vacio();
        for (y0, y1) in self.trozos(w, h) {
            let (ya, yb) = (y0.saturating_sub(1), (y1 + 1).min(h));
            let a = self.sube(&base[ya * w * 4..yb * w * 4]); let b = self.sube(&original[ya * w * 4..yb * w * 4]);
            let pal = (y1 - y0) * wpr;
            let p = P { w: w as u32, filas: (y1 - y0) as u32, wpr: wpr as u32, thr: 0, npal: pal as u32, gx: 0, halo: (y0 - ya) as u32, filas_a: (yb - ya) as u32 };
            let (s, n) = self.lanzar(&self.p_vecinos, &a, &b, &vacio, p, pal, true);
            cuenta += n as usize; bits[y0 * wpr..y1 * wpr].copy_from_slice(&s);
        }
        Mascara { w, h, wpr, bits, cuenta }
    }

    /// La vista «Diferencias» (trabajo::diferencias de la app): la imagen y cuántos píxeles difieren.
    pub fn diferencias(&self, original: &[u8], rec: &[u8], w: usize, h: usize) -> (Vec<u8>, usize) {
        assert_eq!(original.len(), rec.len());
        let mut out = vec![0u8; rec.len()]; let mut cuenta = 0usize; let vacio = self.vacio();
        for (y0, y1) in self.trozos(w, h) {
            let (s0, s1) = (y0 * w * 4, y1 * w * 4);
            let a = self.sube(&original[s0..s1]); let b = self.sube(&rec[s0..s1]);
            let pal = (y1 - y0) * w;
            let p = P { w: w as u32, filas: (y1 - y0) as u32, wpr: 0, thr: 0, npal: pal as u32, gx: 0, halo: 0, filas_a: 0 };
            let (s, n) = self.lanzar(&self.p_dif, &a, &b, &vacio, p, pal, true);
            cuenta += n as usize; out[s0..s1].copy_from_slice(bytemuck::cast_slice(&s));
        }
        (out, cuenta)
    }

    /// La comprobación de arranque: imágenes de prueba con todos los casos (iguales, umbrales, bordes de palabra,
    /// transparencia) en GPU y en CPU. Tiene que coincidir todo.
    pub fn autoprueba(&self) -> bool {
        let mut s = 0x2545F4914F6CDD1Du64;
        let mut azar = || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s };
        for &(w, h) in &[(1usize, 1usize), (33, 7), (97, 41), (300, 3)] {
            let n = w * h;
            let ori: Vec<u8> = (0..n * 4).map(|_| azar() as u8).collect();
            // pintado: copia con cambios pequeños y grandes en algunos píxeles, y alfa cambiado en otros
            let mut px = ori.clone();
            for i in 0..n { let r = azar(); if r % 3 == 0 { let k = (r >> 8) as usize % 3; px[i * 4 + k] = px[i * 4 + k].wrapping_add((r >> 16) as u8 % 9); } if r % 7 == 0 { px[i * 4 + 3] = (r >> 24) as u8; } }
            let mut sv = px.clone(); for i in 0..n { if azar() % 5 == 0 { sv[i * 4 + 1] ^= 1; } }
            let o = self.subir(&ori, w, h);
            for thr in [0u32, 1, 3, 6, 255] {
                let mg = self.mapa(&o, &px, thr); let (mc, nc) = cpu::mapa(&px, &ori, thr);
                if mg.bytes() != mc || mg.cuenta != nc || self.distintos(&o, &px, thr) != nc { return false; }
            }
            let cg = self.corregir(&o, &px, &sv); let (cc, ncc) = cpu::corregir(&ori, &px, &sv);
            if cg.bytes() != cc || cg.cuenta != ncc { return false; }
            let vg = self.vecinos(&px, &ori, w, h); let vc = cpu::vecinos(&px, &ori, w, h);
            if vg.bytes() != vc { return false; }
            if self.diferencias(&ori, &px, w, h) != cpu::diferencias(&ori, &px) { return false; }
        }
        true
    }
}
