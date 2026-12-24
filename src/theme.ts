/**
 * Adaptive frosted-glass theme manager that derives cohesive UI, meter, and EQ colors
 * from the active system/background theme and optional tint color.
 */
import { desktopSyncVibrancy } from './desktop';

export type ThemeMode = 'auto' | 'dark' | 'light';

export interface ThemePreset {
  id: string;
  label: string;
  hex: string;
  neutral?: boolean;
}

export const THEME_PRESETS: ThemePreset[] = [
  { id: 'adaptive', label: 'Neutral Glass', hex: '#8b95a5', neutral: true },
  { id: 'slate', label: 'Cool Slate', hex: '#6488b5' },
  { id: 'sage', label: 'Muted Sage', hex: '#4d9b7c' },
  { id: 'amber', label: 'Warm Sand', hex: '#b88948' },
  { id: 'rose', label: 'Soft Rose', hex: '#b06e7c' },
];

export interface ThemeSettings {
  mode: ThemeMode;
  tintHex: string;
  neutral: boolean;
  glassOpacity: number;
  glassBlur: number;
}

const STORAGE_KEY = 'wam_theme_settings_v1';

export const DEFAULT_THEME: ThemeSettings = {
  mode: 'auto',
  tintHex: '#8b95a5',
  neutral: true,
  glassOpacity: 0.5,
  glassBlur: 20,
};

export function loadThemeSettings(): ThemeSettings {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return DEFAULT_THEME;
    const parsed = JSON.parse(raw) as Partial<ThemeSettings>;
    return {
      mode: parsed.mode === 'dark' || parsed.mode === 'light' || parsed.mode === 'auto' ? parsed.mode : 'auto',
      tintHex: typeof parsed.tintHex === 'string' && /^#[0-9a-fA-F]{6}$/.test(parsed.tintHex) ? parsed.tintHex : DEFAULT_THEME.tintHex,
      neutral: typeof parsed.neutral === 'boolean' ? parsed.neutral : DEFAULT_THEME.neutral,
      glassOpacity: typeof parsed.glassOpacity === 'number' ? Math.min(0.88, Math.max(0.18, parsed.glassOpacity)) : DEFAULT_THEME.glassOpacity,
      glassBlur: typeof parsed.glassBlur === 'number' ? Math.min(36, Math.max(6, parsed.glassBlur)) : DEFAULT_THEME.glassBlur,
    };
  } catch {
    return DEFAULT_THEME;
  }
}

export function saveThemeSettings(settings: ThemeSettings): void {
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(settings));
  } catch {
    // Ignore storage quota or private mode restrictions
  }
}

function hexToRgb(hex: string): [number, number, number] {
  const clean = hex.replace('#', '');
  const num = parseInt(clean, 16);
  return [(num >> 16) & 255, (num >> 8) & 255, num & 255];
}

function rgbToHsl(r: number, g: number, b: number): [number, number, number] {
  const rn = r / 255;
  const gn = g / 255;
  const bn = b / 255;
  const max = Math.max(rn, gn, bn);
  const min = Math.min(rn, gn, bn);
  const l = (max + min) / 2;
  if (max === min) return [0, 0, l];
  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  let h = 0;
  if (max === rn) h = (gn - bn) / d + (gn < bn ? 6 : 0);
  else if (max === gn) h = (bn - rn) / d + 2;
  else h = (rn - gn) / d + 4;
  return [h * 60, s, l];
}

function hslToCss(h: number, sPct: number, lPct: number, alpha = 1): string {
  const hue = ((h % 360) + 360) % 360;
  if (alpha >= 0.999) {
    return `hsl(${Math.round(hue)} ${Math.round(sPct)}% ${Math.round(lPct)}%)`;
  }
  return `hsla(${Math.round(hue)} ${Math.round(sPct)}% ${Math.round(lPct)}% / ${alpha})`;
}

export function resolveThemeMode(mode: ThemeMode): 'dark' | 'light' {
  if (mode !== 'auto') return mode;
  if (typeof window !== 'undefined' && window.matchMedia) {
    return window.matchMedia('(prefers-color-scheme: light)').matches ? 'light' : 'dark';
  }
  return 'dark';
}

export function applyThemeToDocument(settings: ThemeSettings): 'dark' | 'light' {
  const resolved = resolveThemeMode(settings.mode);
  const isLight = resolved === 'light';
  const root = document.documentElement;
  root.setAttribute('data-theme', resolved);

  const [r, g, b] = hexToRgb(settings.tintHex);
  const [hue, rawSat] = rgbToHsl(r, g, b);
  const sat = settings.neutral ? 10 : Math.min(Math.max(rawSat * 100, 18), 46);

  // Subtle surface tint blended with pure neutral dark or light glass
  const baseL = isLight ? 95 : 10;
  const cardL = isLight ? 98 : 13;
  const insetL = isLight ? 91 : 7;
  const tintSat = settings.neutral ? 6 : Math.min(sat * 0.45, 18);

  const op = settings.glassOpacity;
  const winOp = Math.min(0.92, op + 0.22);
  const cardOp = Math.min(0.84, op + 0.06);

  const accentSat = settings.neutral ? 14 : Math.min(sat + 10, 56);
  const accentL = isLight ? 42 : 68;

  const setVar = (name: string, val: string) => root.style.setProperty(name, val);

  setVar('--glass-blur', `${settings.glassBlur}px`);
  setVar('--glass-sat', isLight ? '0.82' : '0.72');
  setVar('--bg-root', hslToCss(hue, tintSat, baseL, op));
  setVar('--bg-surface', hslToCss(hue, tintSat, cardL, cardOp));
  setVar('--bg-surface-strong', hslToCss(hue, tintSat, cardL, winOp));
  setVar('--bg-surface-subtle', isLight ? 'rgba(15, 23, 42, 0.04)' : 'rgba(255, 255, 255, 0.04)');
  setVar('--bg-widget', isLight ? 'rgba(15, 23, 42, 0.07)' : 'rgba(255, 255, 255, 0.08)');
  setVar('--bg-widget-hover', isLight ? 'rgba(15, 23, 42, 0.12)' : 'rgba(255, 255, 255, 0.14)');
  setVar('--bg-inset', hslToCss(hue, tintSat, insetL, isLight ? 0.52 : 0.48));
  setVar('--bg-header', hslToCss(hue, tintSat, insetL, isLight ? 0.65 : 0.62));
  setVar('--bg-menu', hslToCss(hue, tintSat, cardL, 0.94));
  setVar('--select-option-bg', isLight ? '#f3f4f6' : '#181a1f');

  setVar('--border', isLight ? 'rgba(15, 23, 42, 0.11)' : 'rgba(255, 255, 255, 0.10)');
  setVar('--border-strong', isLight ? 'rgba(15, 23, 42, 0.20)' : 'rgba(255, 255, 255, 0.18)');

  setVar('--text', isLight ? '#1f2937' : '#e4e6eb');
  setVar('--text-strong', isLight ? '#0f172a' : '#f8fafc');
  setVar('--text-weak', isLight ? '#526071' : '#9ca3af');
  setVar('--knob-bg', isLight ? '#1e293b' : '#f3f4f6');
  setVar('--knob-border', isLight ? 'rgba(255, 255, 255, 0.6)' : 'rgba(0, 0, 0, 0.45)');

  setVar('--accent', hslToCss(hue, accentSat, accentL));
  setVar('--accent-muted', hslToCss(hue, accentSat * 0.85, isLight ? 48 : 56));
  setVar('--accent-soft', hslToCss(hue, accentSat, accentL, isLight ? 0.16 : 0.18));
  setVar('--accent-border', hslToCss(hue, accentSat, accentL, isLight ? 0.44 : 0.48));
  setVar('--accent-text', isLight ? hslToCss(hue, accentSat + 8, 28) : hslToCss(hue, accentSat, 82));
  setVar('--accent-contrast', isLight ? '#f8fafc' : '#0f172a');

  setVar('--amber', isLight ? '#b47412' : '#d99b26');
  setVar('--amber-soft', isLight ? 'rgba(180, 116, 18, 0.16)' : 'rgba(217, 155, 38, 0.20)');
  setVar('--danger', isLight ? '#c53838' : '#e05252');
  setVar('--danger-soft', isLight ? 'rgba(197, 56, 56, 0.14)' : 'rgba(224, 82, 82, 0.18)');
  setVar('--danger-text', isLight ? '#991b1b' : '#fecaca');

  setVar('--meter-bg', hslToCss(hue, tintSat, insetL, isLight ? 0.45 : 0.56));
  setVar('--meter-green', settings.neutral ? hslToCss(hue, 18, isLight ? 42 : 62) : hslToCss(hue, Math.max(accentSat, 32), isLight ? 40 : 58));
  setVar('--meter-gold', isLight ? '#b47412' : '#d99b26');
  setVar('--meter-red', isLight ? '#c53838' : '#dc4a4a');
  setVar('--meter-tick', isLight ? 'rgba(15, 23, 42, 0.26)' : 'rgba(255, 255, 255, 0.26)');

  // Chart and SVG tokens
  setVar('--chart-grid', isLight ? 'rgba(15, 23, 42, 0.09)' : 'rgba(255, 255, 255, 0.07)');
  setVar('--chart-zero', isLight ? 'rgba(15, 23, 42, 0.22)' : 'rgba(255, 255, 255, 0.20)');
  setVar('--chart-axis', isLight ? '#4b5563' : '#9ca3af');
  setVar('--chart-curve-start', hslToCss(hue, accentSat, isLight ? 38 : 74));
  setVar('--chart-curve-end', hslToCss(hue + 24, accentSat, isLight ? 30 : 86));
  setVar('--chart-fill-top', hslToCss(hue, accentSat, accentL, 0.18));
  setVar('--chart-fill-bot', hslToCss(hue, accentSat, accentL, 0.0));
  setVar('--dot-stroke', isLight ? '#ffffff' : '#0b0d12');

  // Harmonized tonal EQ band colors derived around the active theme hue
  const bandOffsets = [0, 22, -22, 42, -42, 65, -65, 90];
  bandOffsets.forEach((off, idx) => {
    const bSat = settings.neutral ? 20 : Math.min(accentSat + 8, 52);
    const bLight = isLight ? 52 : 70;
    setVar(`--eq-band-${idx}`, hslToCss(hue + off, bSat, bLight));
  });

  // Parameter tier header colors adapted for high contrast in dark & light glass
  setVar('--tier-beginner', hslToCss(hue, Math.max(accentSat, 24), isLight ? 36 : 74));
  setVar('--tier-intermediate', isLight ? '#a16207' : '#eab308');
  setVar('--tier-advanced', isLight ? '#475569' : '#cbd5e1');

  // Mirror glass tint & opacity onto the native Windows DWM Acrylic backdrop when running in Tauri
  desktopSyncVibrancy(!isLight, settings.tintHex, settings.neutral, settings.glassOpacity);

  return resolved;
}
