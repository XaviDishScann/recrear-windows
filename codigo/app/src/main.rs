//! Recrear para Windows: app de escritorio nativa. Sin navegador ni WebView: egui dibuja la interfaz con la GPU (wgpu)
//! y el núcleo en Rust recrea con Skia, igual que la app web.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use eframe::egui;
use recrear_app::app::App;

fn main() -> eframe::Result {
    recrear_nucleo::cpu::relanzar_si_conviene();
    let opciones = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_title("Recrear").with_inner_size([1280.0, 820.0]).with_drag_and_drop(true), ..Default::default() };
    eframe::run_native("Recrear", opciones, Box::new(|_cc| {
        let mut app = App::default();
        if let Some(p) = std::env::args_os().nth(1) { app.inicial = Some(p.into()); }
        Ok(Box::new(app))
    }))
}
