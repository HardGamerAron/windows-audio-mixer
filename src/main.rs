//! Windows Audio Mixer: alkalmazásonkénti hangerőkeverő és mikrofon effektlánc.
//!
//! Fordítás: `cargo build --release`, indítás: `target\release\windows-audio-mixer.exe`.

// Release módban dupla kattintásra ne nyíljon konzolablak.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
mod mic;
#[cfg(windows)]
mod sessions;
#[cfg(windows)]
mod ui;
#[cfg(windows)]
mod widgets;

#[cfg(windows)]
fn main() -> eframe::Result {
    ui::run()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Ez a program csak Windowson fut.");
}
