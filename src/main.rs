#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(dead_code)]

mod app;
mod audio;
mod dsp;
mod dsp_ui;
mod fx;
mod nodes;
mod i18n;
mod model;
mod settings_ui;
mod ui_widgets;

use app::MixerApp;
use eframe::egui;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Windows Audio Mixer")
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
