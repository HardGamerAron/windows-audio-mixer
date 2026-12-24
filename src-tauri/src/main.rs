// Prevents an extra console window from appearing on Windows release builds
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    windows_audio_mixer_lib::run();
}
