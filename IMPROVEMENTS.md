# Windows Audio Mixer — Improvement Roadmap

Audit of the codebase as of 2026-12-31 (v0.1.0, eframe 0.31.1 / cpal 0.15).
Grouped by effort; each item notes *why* it matters, not just *what*.

## P0 — Quick wins (hours of work)

### 1. Fix the version-source-of-truth mismatch
- `installer.iss` hardcodes `MyAppVersion "0.1.0"` while the portable ZIP name
  is generated in the workflow — same root cause, different files. Derive both
  from the tag (or from `Cargo.toml`) so a future `v0.2.0` doesn't ship a
  "v0.1.0" portable next to a "0.2.0" setup.

### 2. Atomic config save
`model.rs:save_config` does `fs::write(path, json)` directly. A crash or power
loss mid-write leaves a truncated `native-config.json`, and `load_config`
silently falls back to defaults — the user loses their whole mixer setup with
no error. Fix: write to `native-config.json.tmp`, then `rename` over the
target. Optionally keep `native-config.json.bak` and warn in the Settings UI.

### 3. Config schema version + migration path
`AppConfig` has no `version` field; migrations are ad-hoc flags like
`dsp_migrated`. Add `config_version: u32` and a `migrate()` chain so future
field renames don't silently reset users. (The existing `old_config_keeps_its_effects`
test shows you already care about this — make it systematic.)

### 4. CI quality gate
`build-windows.yml` only builds on tag/dispatch. Add a push/PR job running
`cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`. Cheap insurance
once tests exist (see P1).

### 5. Bump `eframe` 0.31 → 0.38 (after the splits)
- Latest is **0.38.1**; you're 7 minors behind. Do it *after* the module splits
  (P1 #7) so the migration diff lands on a clean, reviewable surface.

### 6. Release hygiene
- README has no screenshots/GIF; add one hero image (biggest UX win for a release page).
- Consider a CHANGELOG even with `generate_release_notes: true`.

## P1 — Structure & tests (days of work)

### 7. Split the god files
- `settings_ui.rs` — 182 KB, `app.rs` — 155 KB, `dsp_ui.rs` — 82 KB.
- `app.rs` already has clear seams (`draw_top_bar`, `draw_mixer`, `draw_settings`,
  `draw_modal`, tray). Extract into `app/` submodules: `topbar.rs`, `console.rs`,
  `settings.rs`, `modal.rs`, `tray.rs`. Same for `settings_ui/` per tab.
- No behavior change, but makes every future edit cheaper and reviewable.

### 8. Tests for the DSP core
Only 4 unit tests exist (fx.rs ×2, model.rs ×1). The untested, highest-value
targets:
- `dsp.rs`: biquad coefficient correctness (response at fc = 0 dB, known Q),
  `soft_limit` monotonicity/clamp bounds, `StereoRingBuffer` wrap/overflow cases.
- Routing math in `model.rs`: bus/send resolution, solo gating.
- Config round-trip: `save → load → serialize` byte-stability.
- Audio callback smoke test with a mock device (cpal supports this via
  `HostTrait` in tests, or factor the callback into a testable fn).

### 9. Error surfacing
`load_config` and `save_config` swallow all errors (`let _ =`, `.ok()`). Log them
(e.g. a `tracing`-style hook or a status line in Settings) so field reports stop
being guesswork. Same for `build_input_stream`/`build_output_stream` failures —
right now a device that can't open just... doesn't, with no message.

## P2 — Audio engine & features (weeks)

### 10. Exclusive / ASIO-style output path
cpal on WASAPI can request `EventStream` exclusive mode or an ASIO driver via a
third-party host. For a *studio* mixer this is the headline feature: lower
round-trip than shared mode, and it's the natural next step after the DSP racks.
Even just a "dedicated output device" setting (bypass Windows spatial audio,
exclusive mode when available) would set you apart from generic mixers.

### 11. Device hot-plug / state changes
`refresh_devices` exists, but Windows tells you when devices appear/disappear
(`IMnotifyEvent` / `DeviceStateChanged` via cpal's event support or a WTL listener).
Auto-resync instead of requiring a manual refresh when a cable driver or DAC shows up.

### 12. Lock-free meter bank
`MeterBank` is `Mutex<HashMap<..>>`; `read_input_peak` locks on every meter read
every frame. With dozens of channels this is fine-ish, but a fixed-slot array of
`Arc<AtomicU32>` (or `HashMap` → slab with indices) removes the last locks from
the UI hot path. Low priority; only matters if meter FPS goes up or channel counts grow.

### 13. Feature ideas (roadmap fodder)
- **MIDI / control-surface support** if you want DAW-adjacent use.
- **Preset snapshots** of full mixer state (export/import a `.wam` file) — pairs
  naturally with the existing config system.
- **Per-bus sample-rate conversion** for mixed-rate outputs.
- **VST3** (you have VST2/VST3 import — confirm VST3 works end-to-end).

## Suggested order

1. Version-source-of-truth fix + atomic config save + config versioning (P0) — one small PR each.
2. CI gate + tests for `dsp.rs` — makes any later refactor cheap.
3. Split `app.rs`/`settings_ui.rs` into submodules; then the `eframe` bump (P0 #5).
4. Exclusive output / hot-plug as the next headline feature.

---

*Generated from a code audit; file/line references are from the 2026-12-31 snapshot.*