/**
 * Lightweight zero-dependency bridge to the native Tauri v2 Rust backend.
 * Gracefully degrades to no-ops when running in a standard web browser.
 */

interface TauriInternals {
  invoke: <T = unknown>(cmd: string, args?: Record<string, unknown>) => Promise<T>;
}

function getTauri(): TauriInternals | null {
  if (typeof window === 'undefined') return null;
  const w = window as unknown as { __TAURI_INTERNALS__?: TauriInternals };
  return w.__TAURI_INTERNALS__ && typeof w.__TAURI_INTERNALS__.invoke === 'function'
    ? w.__TAURI_INTERNALS__
    : null;
}

export function isDesktopApp(): boolean {
  return getTauri() !== null;
}

function invokeSafe<T = void>(cmd: string, args?: Record<string, unknown>): Promise<T | null> {
  const tauri = getTauri();
  if (!tauri) return Promise.resolve(null);
  return tauri.invoke<T>(cmd, args).catch(() => null);
}

export function desktopMinimize(): void {
  void invokeSafe('window_minimize');
}

export function desktopToggleMaximize(): Promise<boolean | null> {
  return invokeSafe<boolean>('window_toggle_maximize');
}

export function desktopIsMaximized(): Promise<boolean | null> {
  return invokeSafe<boolean>('window_is_maximized');
}

export function desktopHideToTray(): void {
  void invokeSafe('window_hide_to_tray');
}

export function desktopQuit(): void {
  void invokeSafe('window_quit');
}

export function desktopStartDragging(): void {
  void invokeSafe('window_start_dragging');
}

export function desktopSyncVibrancy(
  dark: boolean,
  tintHex: string,
  neutral: boolean,
  glassOpacity: number,
): void {
  if (!isDesktopApp()) return;
  const clean = tintHex.replace('#', '');
  const parsed = parseInt(clean, 16);
  const rawR = Number.isFinite(parsed) ? (parsed >> 16) & 255 : 18;
  const rawG = Number.isFinite(parsed) ? (parsed >> 8) & 255 : 20;
  const rawB = Number.isFinite(parsed) ? parsed & 255 : 24;

  // Blend subtle tint with neutral dark/light base for crisp DWM Acrylic frosted glass
  const base = dark ? 18 : 238;
  const mix = neutral ? 0.08 : 0.22;
  const r = Math.round(base * (1 - mix) + rawR * mix);
  const g = Math.round(base * (1 - mix) + rawG * mix);
  const b = Math.round(base * (1 - mix) + rawB * mix);
  const alpha = Math.round(Math.min(Math.max(glassOpacity * 255 * 0.72, 24), 195));

  void invokeSafe('set_vibrancy_tint', { dark, r, g, b, alpha });
}
