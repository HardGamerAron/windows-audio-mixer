use crate::{mic, sessions, widgets};
use eframe::egui::{self, Color32};
use parking_lot::Mutex;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows_audio_mixer::fx;

/// Melyik EQ van nyitva.
#[derive(Clone, PartialEq)]
enum Target { Input(usize), Output(String) }

struct App {
    strips: Vec<sessions::Strip>,
    refreshed: Instant,
    error: String,
    inputs: Vec<String>,
    outputs: Vec<String>,
    engine: Option<mic::Engine>,
    setup: Arc<Mutex<mic::Setup>>,
    status: Arc<Mutex<mic::Status>>,
    editing: Option<Target>,
    windows_tab: bool,
    fx_editing: Option<usize>,
}

fn picker(ui: &mut egui::Ui, label: &str, list: &[String], selected: &mut String) {
    egui::ComboBox::from_id_salt(label).width(130.0).truncate().selected_text(selected.as_str()).show_ui(ui, |ui| {
        for name in list {
            ui.selectable_value(selected, name.clone(), name);
        }
    });
}

impl App {
    fn new() -> Self {
        let mut app = App {
            strips: Vec::new(),
            refreshed: Instant::now(),
            error: String::new(),
            inputs: mic::device_names(true),
            outputs: mic::device_names(false),
            engine: None,
            setup: Arc::new(Mutex::new(mic::Setup { routes: Vec::new(), buses: Default::default(), })),
            status: Default::default(),
            editing: None,
            windows_tab: false,
            fx_editing: None,
        };
        app.add_route();
        app.refresh();
        app
    }

    fn add_route(&mut self) {
        let first = |l: &Vec<String>| l.first().cloned().unwrap_or_default();
        self.setup.lock().routes.push(mic::Route {
            input: first(&self.inputs),
            output: first(&self.outputs),
            gain_db: 0.0,
            mute: false,
            use_fx: true,
            eq: Default::default(),
            fx: fx::defaults(),
        });
    }

    fn refresh(&mut self) {
        match sessions::list() {
            Ok(s) => (self.strips, self.error) = (s, String::new()),
            Err(e) => self.error = format!("Windows hangrendszer hiba: {e}"),
        }
        self.refreshed = Instant::now();
    }

    fn routes(&mut self, ui: &mut egui::Ui) {
        let running = self.engine.is_some();
        let (mut toggle, mut add) = (false, false);
        let count = self.setup.lock().routes.len();
        ui.horizontal(|ui| {
            toggle = ui.button(if running { "Leállítás" } else { "Indítás" }).clicked();
            add = ui.add_enabled(!running && count < 8, egui::Button::new("+ Bemenet")).clicked();
            ui.weak("Hangszóróval a mikrofon gerjedhet!");
        });
        if add { self.add_route(); }
        let (input_peaks, output_peaks, error) = {
            let s = self.status.lock();
            (s.inputs.clone(), s.outputs.clone(), s.error.clone())
        };
        if let Some(e) = error { ui.colored_label(Color32::RED, e); }
        let height = (ui.available_height() - 190.0).max(180.0);
        {
            let mut guard = self.setup.lock();
            let setup = &mut *guard;
            let mut remove = None;
            egui::ScrollArea::horizontal().show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    for (i, r) in setup.routes.iter_mut().enumerate() {
                        ui.push_id(i, |ui| ui.group(|ui| ui.vertical(|ui| {
                            ui.set_width(140.0);
                            ui.strong(format!("BEMENET {}", i + 1));
                            ui.add_enabled_ui(!running, |ui| {
                                picker(ui, "be", &self.inputs, &mut r.input);
                                picker(ui, "ki", &self.outputs, &mut r.output);
                            });
                            widgets::db_strip(ui, *input_peaks.get(&i).unwrap_or(&0.0), Some(&mut r.gain_db), height);
                            ui.label(format!("{:+.1} dB", r.gain_db));
                            ui.horizontal(|ui| {
                                ui.toggle_value(&mut r.mute, "M");
                                ui.toggle_value(&mut r.use_fx, "FX");
                                if ui.button("EQ").clicked() { self.editing = Some(Target::Input(i)); }
                                if ui.button("FX settings").clicked() { self.fx_editing = Some(i); }
                                if !running && i > 0 && ui.button("x").clicked() { remove = Some(i); }
                            });
                        })));
                    }
                    ui.separator();
                    let mut used: Vec<String> = setup.routes.iter().map(|r| r.output.clone()).collect();
                    used.sort();
                    used.dedup();
                    for name in used {
                        let bus = setup.buses.entry(name.clone()).or_default();
                        ui.push_id(&name, |ui| ui.group(|ui| ui.vertical(|ui| {
                            ui.set_width(140.0);
                            ui.strong("KIMENET");
                            ui.add(egui::Label::new(&name).truncate());
                            ui.add_space(24.0);
                            widgets::db_strip(ui, *output_peaks.get(&name).unwrap_or(&0.0), Some(&mut bus.gain_db), height);
                            ui.label(format!("{:+.1} dB", bus.gain_db));
                            if ui.button("EQ").clicked() { self.editing = Some(Target::Output(name.clone())); }
                        })));
                    }
                });
            });
            if let Some(i) = remove {
                setup.routes.remove(i);
                self.editing = None;
            }
        }
        if toggle {
            *self.status.lock() = Default::default();
            if running {
                self.engine = None;
            } else {
                match mic::Engine::start(self.setup.clone(), self.status.clone()) {
                    Ok(e) => self.engine = Some(e),
                    Err(e) => self.status.lock().error = Some(e),
                }
            }
        }
    }

    fn eq_window(&mut self, ctx: &egui::Context) {
        let Some(target) = self.editing.clone() else { return };
        let mut open = true;
        let mut setup = self.setup.lock();
        let (title, eq) = match &target {
            Target::Input(i) => match setup.routes.get_mut(*i) {
                Some(r) => (format!("EQ - BEMENET {}: {}", i + 1, r.input), &mut r.eq),
                None => return,
            },
            Target::Output(name) => (format!("EQ - KIMENET: {name}"), &mut setup.buses.entry(name.clone()).or_default().eq),
        };
        egui::Window::new(title).id(egui::Id::new("eq")).open(&mut open).default_width(850.0).default_height(650.0).resizable(true)
            .show(ctx, |ui| widgets::eq_editor(ui, eq));
        if !open { self.editing = None; }
    }

    fn fx_window(&mut self, ctx: &egui::Context) {
        let Some(index) = self.fx_editing else { return };
        let mut open = true;
        let mut setup = self.setup.lock();
        let Some(route) = setup.routes.get_mut(index) else { self.fx_editing = None; return };
        egui::Window::new(format!("FX - INPUT {}: {}", index + 1, route.input))
            .id(egui::Id::new(("fx-window", index))).open(&mut open)
            .default_width(760.0).default_height(620.0).resizable(true)
            .show(ctx, |ui| {
                ui.label("Each input has an independent processing chain. Drag the window edges to resize.");
                ui.separator();
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (i, effect) in route.fx.iter_mut().enumerate() {
                        ui.group(|ui| {
                            ui.horizontal(|ui| {
                                ui.checkbox(&mut effect.on, fx::NAMES[i]);
                                ui.weak("Per-input");
                            });
                            ui.label(fx::DESCRIPTIONS[i]);
                            if effect.on {
                                for (value, param) in effect.values.iter_mut().zip(fx::PARAMS[i]) {
                                    ui.add(egui::Slider::new(value, param.1..=param.2).text(param.0));
                                }
                            }
                        });
                        ui.add_space(5.0);
                    }
                });
                ui.separator();
                ui.label("Latency: these six processors do not use look-ahead buffers, so their intentional added delay is approximately 0 ms. Actual end-to-end latency depends on Windows/device buffers and resampling; the app queue can hold up to 100 ms before old audio is discarded.");
            });
        if !open { self.fx_editing = None; }
    }

}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Új vagy bezárt alkalmazások követése (húzás közben nem frissítünk).
        if self.refreshed.elapsed() > Duration::from_secs(2) && !ctx.input(|i| i.pointer.any_down()) {
            self.refresh();
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.windows_tab, false, "Keverő és EQ");
                ui.selectable_value(&mut self.windows_tab, true, "Windows hangerők");
            });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.strong("Audio engine");
                ui.label(if self.engine.is_some() { "Running" } else { "Stopped" });
                ui.separator();
                ui.label(format!("Inputs: {}", self.setup.lock().routes.len()));
                ui.separator();
                ui.label("FX DSP latency: ~0 ms (no look-ahead)");
                ui.separator();
                ui.label("System latency: device/buffer dependent; queue cap 100 ms");
            });
            ui.separator();
            if !self.windows_tab {
                self.routes(ui);
                return;
            }
            if !self.error.is_empty() {
                ui.colored_label(Color32::RED, &self.error);
            }
            let height = (ui.available_height() - 120.0).max(150.0);
            egui::ScrollArea::horizontal().show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    for (i, strip) in self.strips.iter().enumerate() {
                        let Ok((mut volume, mut mute)) = strip.read() else { continue };
                        ui.push_id(i, |ui| {
                            ui.group(|ui| {
                                ui.vertical(|ui| {
                                    ui.set_width(90.0);
                                    ui.add(egui::Label::new(egui::RichText::new(&strip.name).strong()).truncate());
                                    ui.horizontal(|ui| {
                                        widgets::db_strip(ui, strip.peak(), None, height);
                                        ui.spacing_mut().slider_width = height;
                                        if ui.add(egui::Slider::new(&mut volume, 0.0..=1.0).vertical().show_value(false)).changed() {
                                            let _ = strip.set_volume(volume);
                                        }
                                    });
                                    ui.label(format!("{:.0} %", volume * 100.0));
                                    if ui.toggle_value(&mut mute, "Mute").changed() {
                                        let _ = strip.set_mute(mute);
                                    }
                                });
                            });
                        });
                    }
                });
            });
        });
        self.eq_window(ctx);
        self.fx_window(ctx);
        ctx.request_repaint_after(Duration::from_millis(33));
    }
}

pub fn run() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1200.0, 750.0]).with_min_inner_size([850.0, 500.0]),
        ..Default::default()
    };
    eframe::run_native("Windows Audio Mixer", options, Box::new(|cc| {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        Ok(Box::new(App::new()))
    }))
}
