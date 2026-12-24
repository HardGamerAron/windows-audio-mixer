/**
 * Application settings, UI/UX presets, and local persistence helpers.
 */
import { MixerSetup } from './audio/audioEngine';
import { DEFAULT_HOTKEYS, HotkeyActionId } from './hotkeys';
import { AppLanguage, isSupportedLanguage } from './i18n';
import { DEFAULT_THEME, ThemeSettings } from './theme';

export type UiPresetId =
  | 'studio-glass'
  | 'minimal-overlay'
  | 'high-contrast-dark'
  | 'daylight-frost'
  | 'compact-streamer'
  | 'custom';

export interface AppSettings {
  // Startup & system behavior
  launchOnStartup: boolean;
  autoStartEngine: boolean;
  startupDelaySec: number;
  minimizeToTrayOnClose: boolean;
  startMinimizedToTray: boolean;
  persistMixerSetup: boolean;

  // UI/UX layout, language, zoom & visual behavior
  language: AppLanguage;
  uiPreset: UiPresetId;
  uiZoom: number;
  showTelemetryBar: boolean;
  showSignalPath: boolean;
  compactStrips: boolean;
  showPeakHold: boolean;

  // Hotkeys & hardware media key control
  hotkeysEnabled: boolean;
  mediaSessionEnabled: boolean;
  hotkeys: Record<HotkeyActionId, string>;

  // Updates & License
  updateCheckSchedule: UpdateCheckSchedule;
  updateChannel: UpdateChannel;
  lastUpdateCheckAt: number | null;
  lastUpdateVersion: string | null;
  lastUpdateNotes: string | null;
  lastUpdateUrl: string | null;
  licenseAcceptedAt: number | null;
}

export type UpdateCheckSchedule = 'startup' | 'daily' | 'weekly' | 'monthly' | 'never';
export type UpdateChannel = 'stable' | 'prerelease';

export const APP_VERSION = '0.1.0';
export const GITHUB_REPO = 'HardGamerAron/windows-audio-mixer';

export const UPDATE_SCHEDULE_OPTIONS: Array<{
  id: UpdateCheckSchedule;
  label: string;
  description: string;
  intervalMs: number | null;
}> = [
  {
    id: 'startup',
    label: 'Every Startup',
    description: 'Check automatically every time the mixer opens.',
    intervalMs: 0,
  },
  {
    id: 'daily',
    label: 'Every Day',
    description: 'Check at most once every 24 hours.',
    intervalMs: 24 * 60 * 60 * 1000,
  },
  {
    id: 'weekly',
    label: 'Every Week',
    description: 'Check once every 7 days (recommended).',
    intervalMs: 7 * 24 * 60 * 60 * 1000,
  },
  {
    id: 'monthly',
    label: 'Every Month',
    description: 'Check once every 30 days.',
    intervalMs: 30 * 24 * 60 * 60 * 1000,
  },
  {
    id: 'never',
    label: 'Never',
    description: 'Disable automatic background update checks (manual checks still work).',
    intervalMs: null,
  },
];

export function shouldRunScheduledUpdateCheck(settings: AppSettings, now = Date.now()): boolean {
  if (settings.updateCheckSchedule === 'never') return false;
  if (settings.updateCheckSchedule === 'startup') return true;
  if (!settings.lastUpdateCheckAt) return true;
  const opt = UPDATE_SCHEDULE_OPTIONS.find((o) => o.id === settings.updateCheckSchedule);
  if (!opt || opt.intervalMs === null) return false;
  return now - settings.lastUpdateCheckAt >= opt.intervalMs;
}

export interface UiPresetDef {
  id: Exclude<UiPresetId, 'custom'>;
  name: string;
  description: string;
  theme: ThemeSettings;
  layout: Pick<
    AppSettings,
    'showTelemetryBar' | 'showSignalPath' | 'compactStrips' | 'showPeakHold'
  >;
}

export const UI_PRESETS: UiPresetDef[] = [
  {
    id: 'studio-glass',
    name: 'Studio Glass',
    description: 'Balanced frosted neutral glass with full telemetry and standard strips.',
    theme: { ...DEFAULT_THEME },
    layout: {
      showTelemetryBar: true,
      showSignalPath: true,
      compactStrips: false,
      showPeakHold: true,
    },
  },
  {
    id: 'minimal-overlay',
    name: 'Minimal Overlay',
    description: 'Ultra-transparent glass letting the background pass through with minimal chrome.',
    theme: {
      mode: 'auto',
      tintHex: '#8b95a5',
      neutral: true,
      glassOpacity: 0.28,
      glassBlur: 14,
    },
    layout: {
      showTelemetryBar: false,
      showSignalPath: false,
      compactStrips: true,
      showPeakHold: true,
    },
  },
  {
    id: 'high-contrast-dark',
    name: 'Deep Slate',
    description: 'Higher-opacity cool slate glass for crisp readability over busy wallpapers.',
    theme: {
      mode: 'dark',
      tintHex: '#6488b5',
      neutral: false,
      glassOpacity: 0.74,
      glassBlur: 24,
    },
    layout: {
      showTelemetryBar: true,
      showSignalPath: true,
      compactStrips: false,
      showPeakHold: true,
    },
  },
  {
    id: 'daylight-frost',
    name: 'Daylight Frost',
    description: 'Bright frosted glass tuned for light desktop themes and daytime clarity.',
    theme: {
      mode: 'light',
      tintHex: '#6488b5',
      neutral: false,
      glassOpacity: 0.62,
      glassBlur: 22,
    },
    layout: {
      showTelemetryBar: true,
      showSignalPath: false,
      compactStrips: false,
      showPeakHold: true,
    },
  },
  {
    id: 'compact-streamer',
    name: 'Compact Streamer',
    description: 'Tighter channel strips with sage accents so more inputs fit side-by-side.',
    theme: {
      mode: 'dark',
      tintHex: '#4d9b7c',
      neutral: false,
      glassOpacity: 0.56,
      glassBlur: 18,
    },
    layout: {
      showTelemetryBar: true,
      showSignalPath: false,
      compactStrips: true,
      showPeakHold: true,
    },
  },
];

export const DEFAULT_APP_SETTINGS: AppSettings = {
  launchOnStartup: false,
  autoStartEngine: false,
  startupDelaySec: 3,
  minimizeToTrayOnClose: true,
  startMinimizedToTray: false,
  persistMixerSetup: true,
  language: 'en',
  uiPreset: 'studio-glass',
  uiZoom: 1,
  showTelemetryBar: true,
  showSignalPath: true,
  compactStrips: false,
  showPeakHold: true,
  hotkeysEnabled: true,
  mediaSessionEnabled: true,
  hotkeys: { ...DEFAULT_HOTKEYS },
  updateCheckSchedule: 'weekly',
  updateChannel: 'stable',
  lastUpdateCheckAt: null,
  lastUpdateVersion: null,
  lastUpdateNotes: null,
  lastUpdateUrl: null,
  licenseAcceptedAt: null,
};

const SETTINGS_KEY = 'wam_app_settings_v1';
const SETUP_KEY = 'wam_mixer_setup_v1';
const VST_KEY = 'wam_vst_library_v1';

export type VstFormat = 'VST3' | 'VST2' | 'Worklet';

export interface VstPluginEntry {
  id: string;
  name: string;
  fileName: string;
  format: VstFormat;
  path: string;
  sizeBytes: number;
  enabled: boolean;
  addedAt: number;
}

export interface VstLibraryState {
  searchPaths: string[];
  plugins: VstPluginEntry[];
}

export const DEFAULT_VST_SEARCH_PATHS: string[] = [
  'C:\\Program Files\\Common Files\\VST3',
  'C:\\Program Files\\VstPlugins',
  'C:\\Program Files (x86)\\Steinberg\\VstPlugins',
];

export function clampUiZoom(z: number): number {
  if (!Number.isFinite(z)) return 1;
  return Math.min(1.35, Math.max(0.75, Math.round(z * 100) / 100));
}

export function applyUiZoomToDocument(zoom: number): void {
  const safe = clampUiZoom(zoom);
  document.documentElement.style.setProperty('--ui-zoom', String(safe));
}

export function loadAppSettings(): AppSettings {
  try {
    const raw = window.localStorage.getItem(SETTINGS_KEY);
    if (!raw) return DEFAULT_APP_SETTINGS;
    const parsed = JSON.parse(raw) as Partial<AppSettings>;
    return {
      launchOnStartup: Boolean(parsed.launchOnStartup),
      autoStartEngine: Boolean(parsed.autoStartEngine),
      startupDelaySec:
        typeof parsed.startupDelaySec === 'number'
          ? Math.min(30, Math.max(0, Math.round(parsed.startupDelaySec)))
          : DEFAULT_APP_SETTINGS.startupDelaySec,
      minimizeToTrayOnClose:
        typeof parsed.minimizeToTrayOnClose === 'boolean'
          ? parsed.minimizeToTrayOnClose
          : DEFAULT_APP_SETTINGS.minimizeToTrayOnClose,
      startMinimizedToTray: Boolean(parsed.startMinimizedToTray),
      persistMixerSetup:
        typeof parsed.persistMixerSetup === 'boolean'
          ? parsed.persistMixerSetup
          : DEFAULT_APP_SETTINGS.persistMixerSetup,
      language: isSupportedLanguage(parsed.language)
        ? parsed.language
        : DEFAULT_APP_SETTINGS.language,
      uiPreset:
        typeof parsed.uiPreset === 'string'
          ? (parsed.uiPreset as UiPresetId)
          : DEFAULT_APP_SETTINGS.uiPreset,
      uiZoom:
        typeof parsed.uiZoom === 'number'
          ? clampUiZoom(parsed.uiZoom)
          : DEFAULT_APP_SETTINGS.uiZoom,
      showTelemetryBar:
        typeof parsed.showTelemetryBar === 'boolean'
          ? parsed.showTelemetryBar
          : DEFAULT_APP_SETTINGS.showTelemetryBar,
      showSignalPath:
        typeof parsed.showSignalPath === 'boolean'
          ? parsed.showSignalPath
          : DEFAULT_APP_SETTINGS.showSignalPath,
      compactStrips: Boolean(parsed.compactStrips),
      showPeakHold:
        typeof parsed.showPeakHold === 'boolean'
          ? parsed.showPeakHold
          : DEFAULT_APP_SETTINGS.showPeakHold,
      hotkeysEnabled:
        typeof parsed.hotkeysEnabled === 'boolean'
          ? parsed.hotkeysEnabled
          : DEFAULT_APP_SETTINGS.hotkeysEnabled,
      mediaSessionEnabled:
        typeof parsed.mediaSessionEnabled === 'boolean'
          ? parsed.mediaSessionEnabled
          : DEFAULT_APP_SETTINGS.mediaSessionEnabled,
      hotkeys: {
        ...DEFAULT_HOTKEYS,
        ...(parsed.hotkeys && typeof parsed.hotkeys === 'object' ? parsed.hotkeys : {}),
      },
      updateCheckSchedule:
        parsed.updateCheckSchedule === 'startup' ||
        parsed.updateCheckSchedule === 'daily' ||
        parsed.updateCheckSchedule === 'weekly' ||
        parsed.updateCheckSchedule === 'monthly' ||
        parsed.updateCheckSchedule === 'never'
          ? parsed.updateCheckSchedule
          : DEFAULT_APP_SETTINGS.updateCheckSchedule,
      updateChannel:
        parsed.updateChannel === 'prerelease' ? 'prerelease' : DEFAULT_APP_SETTINGS.updateChannel,
      lastUpdateCheckAt:
        typeof parsed.lastUpdateCheckAt === 'number' ? parsed.lastUpdateCheckAt : null,
      lastUpdateVersion:
        typeof parsed.lastUpdateVersion === 'string' ? parsed.lastUpdateVersion : null,
      lastUpdateNotes:
        typeof parsed.lastUpdateNotes === 'string' ? parsed.lastUpdateNotes : null,
      lastUpdateUrl: typeof parsed.lastUpdateUrl === 'string' ? parsed.lastUpdateUrl : null,
      licenseAcceptedAt:
        typeof parsed.licenseAcceptedAt === 'number' ? parsed.licenseAcceptedAt : null,
    };
  } catch {
    return DEFAULT_APP_SETTINGS;
  }
}

export function saveAppSettings(settings: AppSettings): void {
  try {
    window.localStorage.setItem(SETTINGS_KEY, JSON.stringify(settings));
  } catch {
    // Ignore storage quota or private mode restrictions
  }
}

export function loadVstLibrary(): VstLibraryState {
  try {
    const raw = window.localStorage.getItem(VST_KEY);
    if (!raw) {
      return { searchPaths: [...DEFAULT_VST_SEARCH_PATHS], plugins: [] };
    }
    const parsed = JSON.parse(raw) as Partial<VstLibraryState>;
    return {
      searchPaths: Array.isArray(parsed.searchPaths)
        ? parsed.searchPaths.filter((p): p is string => typeof p === 'string' && p.trim().length > 0)
        : [...DEFAULT_VST_SEARCH_PATHS],
      plugins: Array.isArray(parsed.plugins) ? parsed.plugins : [],
    };
  } catch {
    return { searchPaths: [...DEFAULT_VST_SEARCH_PATHS], plugins: [] };
  }
}

export function saveVstLibrary(state: VstLibraryState): void {
  try {
    window.localStorage.setItem(VST_KEY, JSON.stringify(state));
  } catch {
    // Ignore storage quota or private mode restrictions
  }
}

export function loadSavedMixerSetup(): MixerSetup | null {
  try {
    const raw = window.localStorage.getItem(SETUP_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as MixerSetup;
    if (!parsed || !Array.isArray(parsed.routes) || parsed.routes.length === 0) {
      return null;
    }
    return parsed;
  } catch {
    return null;
  }
}

export function saveMixerSetup(setup: MixerSetup): void {
  try {
    window.localStorage.setItem(SETUP_KEY, JSON.stringify(setup));
  } catch {
    // Ignore storage quota or private mode restrictions
  }
}

export function clearSavedMixerSetup(): void {
  try {
    window.localStorage.removeItem(SETUP_KEY);
  } catch {
    // Ignore storage errors
  }
}
