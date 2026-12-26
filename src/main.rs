#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(dead_code)]

mod app;
mod apps;
mod audio;
mod dsp;
mod dsp_ui;
mod fx;
mod nodes;
mod i18n;
mod model;
mod settings_ui;
mod tray;
mod ui_widgets;

use app::MixerApp;
use eframe::egui;

fn load_window_icon() -> egui::IconData {
    const BYTES: &[u8] = include_bytes!("../assets/icon_64.rgba");
    egui::IconData {
        rgba: BYTES.to_vec(),
        width: 64,
        height: 64,
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Windows Audio Mixer")
            .with_icon(std::sync::Arc::new(load_window_icon()))
            .with_decorations(false)
            .with_resizable(true)
            .with_inner_size([1380.0, 820.0])
            .with_min_inner_size([640.0, 460.0]),
        vsync: true,
        multisampling: 0,
        depth_buffer: 0,
        stencil_buffer: 0,
        hardware_acceleration: eframe::HardwareAcceleration::Preferred,
        ..Default::default()
    };

    eframe::run_native(
        "Windows Audio Mixer",
        options,
        Box::new(|cc| Ok(Box::new(MixerApp::new(cc)))),
    )
}
