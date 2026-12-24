/**
 * Keyboard and hardware media-key hotkey normalization, matching, and metadata.
 */

export type HotkeyActionId =
  | 'toggleEngine'
  | 'toggleMasterMute'
  | 'masterVolUp'
  | 'masterVolDown'
  | 'toggleMicMute'
  | 'toggleInput1Fx'
  | 'toggleTray';

export interface HotkeyActionDef {
  id: HotkeyActionId;
  label: string;
  description: string;
  defaultBinding: string;
}

export const HOTKEY_ACTIONS: HotkeyActionDef[] = [
  {
    id: 'toggleEngine',
    label: 'Start / Stop Audio Engine',
    description: 'Toggle live Web Audio routing and DSP processing on or off.',
    defaultBinding: 'Ctrl+Shift+E',
  },
  {
    id: 'toggleMasterMute',
    label: 'Mute / Unmute Master Output',
    description: 'Silence or restore the master output stage (compatible with Media Mute key).',
    defaultBinding: 'AudioVolumeMute',
  },
  {
    id: 'masterVolUp',
    label: 'Master Volume +5%',
    description: 'Step master output level upward (compatible with Volume Up media key).',
    defaultBinding: 'AudioVolumeUp',
  },
  {
    id: 'masterVolDown',
    label: 'Master Volume -5%',
    description: 'Step master output level downward (compatible with Volume Down media key).',
    defaultBinding: 'AudioVolumeDown',
  },
  {
    id: 'toggleMicMute',
    label: 'Mute / Unmute Input 1 (Mic)',
    description: 'Toggle mute on the primary microphone input strip.',
    defaultBinding: 'Ctrl+Shift+M',
  },
  {
    id: 'toggleInput1Fx',
    label: 'Bypass / Enable Input 1 FX Chain',
    description: 'Toggle the 7-node FX chain bypass on Input 1.',
    defaultBinding: 'Ctrl+Shift+F',
  },
  {
    id: 'toggleTray',
    label: 'Show / Minimize to Tray',
    description: 'Switch between the full mixer window and the compact system tray dock.',
    defaultBinding: 'Ctrl+Shift+H',
  },
];

export const MEDIA_KEY_PRESETS: Array<{ code: string; label: string }> = [
  { code: 'MediaPlayPause', label: 'Play / Pause' },
  { code: 'MediaStop', label: 'Media Stop' },
  { code: 'MediaTrackNext', label: 'Next Track' },
  { code: 'MediaTrackPrevious', label: 'Prev Track' },
  { code: 'AudioVolumeMute', label: 'Volume Mute' },
  { code: 'AudioVolumeUp', label: 'Volume Up' },
  { code: 'AudioVolumeDown', label: 'Volume Down' },
];

export const DEFAULT_HOTKEYS: Record<HotkeyActionId, string> = HOTKEY_ACTIONS.reduce(
  (acc, item) => {
    acc[item.id] = item.defaultBinding;
    return acc;
  },
  {} as Record<HotkeyActionId, string>,
);

const MEDIA_KEY_ALIASES: Record<string, string> = {
  MediaPlayPause: 'MediaPlayPause',
  MediaPlay: 'MediaPlayPause',
  MediaPause: 'MediaPlayPause',
  MediaStop: 'MediaStop',
  MediaTrackNext: 'MediaTrackNext',
  MediaTrackPrevious: 'MediaTrackPrevious',
  AudioVolumeMute: 'AudioVolumeMute',
  VolumeMute: 'AudioVolumeMute',
  AudioVolumeUp: 'AudioVolumeUp',
  VolumeUp: 'AudioVolumeUp',
  AudioVolumeDown: 'AudioVolumeDown',
  VolumeDown: 'AudioVolumeDown',
  LaunchMediaPlayer: 'LaunchMediaPlayer',
  MediaSelect: 'MediaSelect',
};

const MODIFIER_KEYS = new Set([
  'Control',
  'Shift',
  'Alt',
  'Meta',
  'OS',
  'AltGraph',
  'CapsLock',
  'NumLock',
]);

/** Extract a canonical key token from a KeyboardEvent, supporting media keys and standard keys. */
export function normalizeKeyToken(e: KeyboardEvent): string | null {
  if (MODIFIER_KEYS.has(e.key)) return null;

  if (MEDIA_KEY_ALIASES[e.key]) {
    return MEDIA_KEY_ALIASES[e.key];
  }
  if (MEDIA_KEY_ALIASES[e.code]) {
    return MEDIA_KEY_ALIASES[e.code];
  }
  if (e.key === ' ' || e.code === 'Space') return 'Space';
  if (/^F\d{1,2}$/i.test(e.key)) return e.key.toUpperCase();
  if (e.code.startsWith('Key') && e.code.length === 4) {
    return e.code.slice(3).toUpperCase();
  }
  if (e.code.startsWith('Digit') && e.code.length === 6) {
    return e.code.slice(5);
  }
  if (e.key.length === 1) {
    return e.key.toUpperCase();
  }
  return e.key;
}

/** Build a human-readable binding string from a KeyboardEvent (returns null for bare modifier presses). */
export function formatHotkeyFromEvent(e: KeyboardEvent): string | null {
  const key = normalizeKeyToken(e);
  if (!key) return null;

  const isMedia = Boolean(MEDIA_KEY_ALIASES[key]);
  if (isMedia) return key;

  const parts: string[] = [];
  if (e.ctrlKey) parts.push('Ctrl');
  if (e.altKey) parts.push('Alt');
  if (e.shiftKey) parts.push('Shift');
  if (e.metaKey) parts.push('Meta');
  parts.push(key);
  return parts.join('+');
}

/** Return true if the KeyboardEvent matches a stored hotkey binding string. */
export function matchesHotkey(e: KeyboardEvent, binding: string): boolean {
  const clean = binding.trim();
  if (!clean) return false;

  const parts = clean.split('+').map((p) => p.trim());
  const targetKey = parts[parts.length - 1];
  const eventKey = normalizeKeyToken(e);
  if (!eventKey || eventKey.toLowerCase() !== targetKey.toLowerCase()) return false;

  // Hardware media keys match regardless of accidental modifiers unless modifiers were explicitly bound
  const hasExplicitModifiers = parts.length > 1;
  if (MEDIA_KEY_ALIASES[targetKey] && !hasExplicitModifiers) {
    return true;
  }

  const reqCtrl = parts.includes('Ctrl');
  const reqAlt = parts.includes('Alt');
  const reqShift = parts.includes('Shift');
  const reqMeta = parts.includes('Meta');

  return (
    e.ctrlKey === reqCtrl &&
    e.altKey === reqAlt &&
    e.shiftKey === reqShift &&
    e.metaKey === reqMeta
  );
}

export function isMediaKeyBinding(binding: string): boolean {
  const last = binding.split('+').pop()?.trim() ?? '';
  return Boolean(MEDIA_KEY_ALIASES[last]);
}

export function formatBindingDisplay(binding: string): string {
  if (!binding) return 'Unbound';
  const preset = MEDIA_KEY_PRESETS.find((m) => m.code === binding);
  if (preset) return `${preset.label} (${binding})`;
  return binding;
}
