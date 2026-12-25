import { EqKind } from '../../audio/eq';
import { TranslationDict } from '../types';

export const en: TranslationDict = {
  localeTag: 'en-US',
  tabs: {
    mixer: 'Mixer & EQ',
    windows: 'System Volumes',
    settings: 'Settings',
  },
  theme: {
    button: 'Theme',
    buttonTitle: 'Adapt UI colors & frosted glass to your background',
    backgroundMode: 'Background Mode',
    modes: { auto: 'AUTO', dark: 'DARK', light: 'LIGHT' },
    adoptTint: 'Adopt Theme Tint',
    customTintTitle: 'Pick custom background tint color',
    glassOpacity: 'Glass Opacity',
    backdropBlur: 'Backdrop Blur',
    resetTheme: 'RESET THEME',
    presets: {
      adaptive: 'Neutral Glass',
      slate: 'Cool Slate',
      sage: 'Muted Sage',
      amber: 'Warm Sand',
      rose: 'Soft Rose',
    },
  },
  cornerClose: {
    minimizeTip: 'Minimize to tray (audio engine keeps running)',
    stopTip: 'Stop audio engine & close sub-windows',
  },
  startup: {
    autoStartingIn: 'Auto-starting audio engine in',
    startNow: 'Start Now',
    cancel: 'Cancel',
  },
  telemetry: {
    audioEngine: 'AUDIO ENGINE',
    running: 'Running',
    stopped: 'Stopped',
    sampleRateBlock: 'SAMPLE RATE / BLOCK',
    smp: 'smp',
    activeIoFx: 'ACTIVE I/O & FX',
    inUnit: 'in',
    outUnit: 'out',
    fxUnit: 'FX',
    fxDspDelay: 'FX DSP DELAY',
    estTotalLatency: 'EST. TOTAL LATENCY',
    blkUnit: 'blk',
    masterPeak: 'MASTER PEAK',
  },
  latencyBar: {
    starting: 'STARTING',
    online: 'ONLINE',
    offline: 'OFFLINE',
    hwBtn: 'HW',
    busBtn: 'BUS',
    hwTitleAttr: 'Inspect Hardware Path Latency breakdown',
    busTitleAttr: 'Inspect Bus & FX Path Latency breakdown',
    onlineTip: 'Audio engine online — click to stop',
    offlineTip: 'Audio engine offline — click to start',
    hwPopTitle: 'HW PATH LATENCY',
    busPopTitle: 'BUS PATH LATENCY',
    total: 'TOTAL',
    mixerEngine: 'MIXER ENGINE',
    audioIoHw: 'AUDIO I/O HARDWARE',
    yourEffects: 'YOUR EFFECTS',
    potentialWithBypassed: 'POTENTIAL (WITH BYPASSED)',
    audioDriverOutput: 'AUDIO DRIVER / OUTPUT',
    downstreamApp: 'DOWNSTREAM APP',
    hwPopDesc: (blockSize, maxFxMs) =>
      `Engine portion ≈ one buffer period (${blockSize} samples). Audio hardware delay comes from your sound device's own buffer, whether that is an audio interface, a USB mic, or the built-in sound card; a smaller buffer lowers it. Effects and plugins add their own latency—active FX currently add +${maxFxMs} ms.`,
    busPopDesc:
      'Engine portion ≈ one audio block period. Lowering your audio interface buffer size reduces hardware delay. Each input bus sums engine buffering, its active FX chain, and hardware I/O. Bypassed plugins do not add live latency in Web Audio, though removing unused nodes keeps potential delay at zero.',
  },
  mixer: {
    start: 'Start',
    stop: 'Stop',
    addInput: '+ Input',
    addOutput: '+ Output',
    addInputTip: 'Create a new input channel strip',
    addOutputTip: 'Create a new output bus strip',
    feedbackWarning: 'Speakers with a microphone may cause feedback!',
    signalPath: 'Input → 7-Node FX → Fader → Output Bus → Output EQ',
    sliderHint: 'Scroll sliders · Double-click to reset',
    noInputsTitle: 'NO INPUTS',
    noInputsDesc: 'Create an input channel to capture audio or test signal.',
    noOutputsTitle: 'NO OUTPUTS',
    noOutputsDesc: 'Create an output bus to route inputs to speakers or a virtual monitor.',
    inputTitle: (n) => `INPUT ${n}`,
    outputTitle: (n) => `OUTPUT ${n}`,
    outputNamePlaceholder: (n) => `Output ${n}`,
    deleteInputTip: 'Delete this input channel',
    deleteOutputTip: 'Delete this output bus',
    unassignedOutput: 'Unassigned (No Output)',
    virtualBus: 'Virtual Bus (Monitor Only)',
    selectSinkTip: 'Select physical speaker or virtual bus',
    renameBusTip: 'Rename output bus',
    copyBtn: 'Copy',
    copyBtnTip: 'Copy or paste FX, EQ, and fader settings between sources',
    clipboardInput: (n) => `Clipboard (Input ${n})`,
    copyAllChain: 'Copy FX + EQ + Gain',
    pasteAllChain: 'Paste copied FX + EQ + Gain',
    pasteEqOnly: 'Paste copied EQ only',
    copyFromSource: 'Copy From Source',
    inShort: (n) => `IN ${n}`,
    allShort: 'All',
    fxShort: 'FX',
    eqShort: 'EQ',
    applyToOthers: 'Apply To All Others',
    allFxGain: 'All (FX+Gain)',
    eqOnly: 'EQ Only',
    peak: 'PEAK',
    dsp: 'DSP',
    chain: 'CHAIN',
    outStat: 'OUT',
    on: 'ON',
    byp: 'BYP',
    muteShort: 'M',
    fxRack: 'FX Rack',
    pasteEq: 'Paste EQ',
    pasteEqTip: 'Paste copied EQ onto this output bus',
    deviceFallbacks: {
      defaultMic: 'Default Microphone',
      defaultSpeaker: 'Default Speaker',
      testSignal: 'Test Signal (Voice Synth)',
    },
  },
  windowsTab: {
    notice:
      'Per-application Windows Core Audio sessions (WASAPI / IAudioSessionManager2) are not exposed in browser sandboxes. The two strips below control the live Web Audio master and microphone levels.',
    masterVolume: 'MASTER VOLUME',
    microphone: 'MICROPHONE',
    mute: 'Mute',
  },
  trayDock: {
    title: 'Windows Audio Mixer',
    doubleClickTip: 'Double-click to restore mixer window',
    startingIn: (sec) => `Starting in ${sec}s`,
    running: 'Running',
    stopped: 'Stopped',
    start: 'Start',
    stop: 'Stop',
    mute: 'Mute',
    unmute: 'Unmute',
    restore: 'Restore',
  },
  settings: {
    subTabs: {
      general: 'General, UI/UX & Hotkeys',
      vst: 'VST 2 / 3 Import',
      updates: 'Update Checker',
      license: 'License Agreement',
    },
    languageCard: {
      title: 'Language',
      subtitle: 'Choose the display language for the entire mixer, FX rack, and settings',
      currentLabel: 'Active',
      scrollHint: 'Scroll to browse all 7 languages',
    },
    startupCard: {
      title: 'Startup & System Tray',
      subtitle: 'Launch behavior, startup delay, and corner × action',
      launchOnStartup: 'Launch on OS Startup',
      launchOnStartupDesc:
        'Automatically start when signing into your desktop (applies to installed desktop/PWA wrappers; browser tabs require opening the app).',
      autoStartEngine: 'Auto-Start Audio Engine on Open',
      autoStartEngineDesc:
        'Automatically initialize microphone capture and DSP routing when the app opens.',
      startupDelay: 'Startup Delay',
      instant: '0 s (Instant)',
      startupDelayDesc:
        'Wait time before auto-starting the audio engine so USB microphones and audio interfaces finish initializing first.',
      minimizeToTrayOnClose: 'Minimize to Tray on Corner ×',
      minimizeToTrayOnCloseDesc:
        'Keep the mixer running in the mini tray dock when clicking the top-right × button instead of stopping the engine.',
      startMinimizedToTray: 'Start Minimized to Tray',
      startMinimizedToTrayDesc:
        'Open directly into the compact tray dock on startup (requires tray minimize enabled).',
      minimizeNow: 'Minimize to Tray Now',
    },
    uiCard: {
      title: 'UI / UX Presets & Zoom',
      customBadge: 'Custom',
      subtitle: 'One-click visual profiles plus overall interface zoom (window scale)',
      zoomTitle: 'Zoom (Window Size)',
      zoomDesc:
        'Scale controls, faders, text, and floating windows from 75% to 135%. Double-click slider to reset to 100%.',
      zoomSliderTip: 'Scroll to scale UI zoom · Double-click to reset to 100%',
      presets: {
        'studio-glass': {
          name: 'Studio Glass',
          description: 'Balanced frosted neutral glass with full telemetry and standard strips.',
        },
        'minimal-overlay': {
          name: 'Minimal Overlay',
          description:
            'Ultra-transparent glass letting the background pass through with minimal chrome.',
        },
        'high-contrast-dark': {
          name: 'Deep Slate',
          description:
            'Higher-opacity cool slate glass for crisp readability over busy wallpapers.',
        },
        'daylight-frost': {
          name: 'Daylight Frost',
          description:
            'Bright frosted glass tuned for light desktop themes and daytime clarity.',
        },
        'compact-streamer': {
          name: 'Compact Streamer',
          description:
            'Tighter channel strips with sage accents so more inputs fit side-by-side.',
        },
      },
    },
    hotkeysCard: {
      title: 'Hotkeys & Media Keys',
      subtitle:
        'Bind keyboard shortcuts or hardware media keys (Play/Pause, Stop, Volume Mute/Up/Down)',
      lastPrefix: 'Last:',
      enableHotkeys: 'Enable Hotkeys',
      enableHotkeysDesc:
        'Listen for keyboard shortcuts and media keys across tabs and tray mode.',
      mediaSession: 'Hardware Media Session API',
      mediaSessionDesc:
        'Sync Play/Pause/Stop transport keys via browser Media Session when running.',
      mediaTag: 'MEDIA',
      unbound: 'Unbound',
      record: 'Record',
      pressKey: 'Press Key / Media...',
      mediaKeyPlaceholder: 'Media Key...',
      mediaKeyTitle: 'Quick-assign a hardware media key',
      clearHotkey: 'Clear hotkey',
      tipPrefix: 'Tip:',
      tipBody:
        'Click Record and press any combo or media key (Esc cancels), or pick a media key directly if your OS intercepts hardware volume keys.',
      resetDefaults: 'Reset Default Hotkeys',
      resetFeedback: 'Reset hotkeys to defaults',
      boundFeedback: (binding) => `Bound: ${binding}`,
      actions: {
        toggleEngine: {
          label: 'Start / Stop Audio Engine',
          description: 'Toggle live Web Audio routing and DSP processing on or off.',
        },
        toggleMasterMute: {
          label: 'Mute / Unmute Master Output',
          description:
            'Silence or restore the master output stage (compatible with Media Mute key).',
        },
        masterVolUp: {
          label: 'Master Volume +5%',
          description:
            'Step master output level upward (compatible with Volume Up media key).',
        },
        masterVolDown: {
          label: 'Master Volume -5%',
          description:
            'Step master output level downward (compatible with Volume Down media key).',
        },
        toggleMicMute: {
          label: 'Mute / Unmute Input 1 (Mic)',
          description: 'Toggle mute on the primary microphone input strip.',
        },
        toggleInput1Fx: {
          label: 'Bypass / Enable Input 1 FX Chain',
          description: 'Toggle the 7-node FX chain bypass on Input 1.',
        },
        toggleTray: {
          label: 'Show / Minimize to Tray',
          description:
            'Switch between the full mixer window and the compact system tray dock.',
        },
      },
      mediaPresets: {
        MediaPlayPause: 'Play / Pause',
        MediaStop: 'Media Stop',
        MediaTrackNext: 'Next Track',
        MediaTrackPrevious: 'Prev Track',
        AudioVolumeMute: 'Volume Mute',
        AudioVolumeUp: 'Volume Up',
        AudioVolumeDown: 'Volume Down',
      },
      mediaPlayLabel: 'Media Session: Play -> Start Engine',
      mediaPauseLabel: 'Media Session: Pause -> Master Mute',
      mediaStopLabel: 'Media Session: Stop -> Stop Engine',
    },
    interfaceCard: {
      title: 'Interface & Metering',
      subtitle: 'Fine-tune layout elements and peak indicators',
      showTelemetryBar: 'Show Top Telemetry Cards',
      showTelemetryBarDesc:
        'Display sample rate, active FX count, DSP delay, total latency, and master peak cards.',
      showSignalPath: 'Show Signal Path Hint',
      showSignalPathDesc: 'Show the live routing order summary in the top bar.',
      compactStrips: 'Compact Channel Strips',
      compactStripsDesc:
        'Narrow input and output cards so more sources fit side-by-side without scrolling.',
      showPeakHold: 'Meter Peak-Hold Marker',
      showPeakHoldDesc: 'Draw a decaying high-water mark line on dB meter bars.',
      persistMixerSetup: 'Remember Mixer Routing & FX',
      persistMixerSetupDesc:
        'Save inputs, fader levels, 7-node FX chains, and output EQs across reloads.',
    },
    maintenanceCard: {
      title: 'Controls & Maintenance',
      subtitle: 'Quick interactions and saved state management',
      scrollWheel: 'Scroll Wheel',
      scrollWheelDesc:
        'Adjust any slider, fader, or EQ band Q vertically (hold Shift for 4× speed)',
      doubleClick: 'Double-Click',
      doubleClickDesc: 'Reset any slider, fader, or EQ gain back to 0 / default',
      copyPaste: 'Copy / Paste',
      copyPasteDesc:
        'Duplicate full FX chains, individual FX nodes, or EQ curves across sources',
      windowEdges: 'Window Edges',
      windowEdgesDesc: 'Drag any side or corner of floating FX & EQ windows to resize',
      resetSettingsBtn: 'Reset Settings & Theme',
      clearSetupBtn: 'Clear Saved Mixer Setup',
      resetSettingsFeedback: 'Settings, zoom, hotkeys, language, and theme restored to defaults.',
      clearSetupFeedback: 'Saved mixer routing cleared and reset to 1 default input & output.',
    },
  },
  vst: {
    notice:
      'Import VST2 (.dll), VST3 (.vst3), or Web Audio AudioWorklet (.js / .wasm) plugins into your library. Native Windows C++ VST2/VST3 binaries are cataloged for your desktop host profile, as browser sandboxes cannot execute native DLLs directly.',
    importTitle: 'Import VST2 / VST3 Plugins',
    importSub: 'Pick plugin files, scan a local VST directory, or drag-and-drop below',
    dropTitle: 'Drop .vst3, .dll, or AudioWorklet files here',
    dropDesc: 'Supports VST3 bundles/files, VST2 DLLs, and Web Audio DSP modules',
    importFilesBtn: 'Import Plugin File(s)',
    scanFolderBtn: 'Scan Local Folder...',
    sourceDrop: 'dropped files',
    sourcePicker: 'file picker',
    sourceFolder: 'folder scan',
    importedSummary: (count, source) =>
      `Imported ${count} plugin${count === 1 ? '' : 's'} from ${source}.`,
    noSupportedSummary: (source) =>
      `No supported .vst3, .dll, .js, or .wasm files found in ${source}.`,
    alreadyInLibSummary: (source) =>
      `All selected plugins from ${source} are already in your library.`,
    clearedSummary: 'Cleared imported plugin library.',
    searchPathsTitle: 'Configured VST2 / VST3 Search Paths',
    searchPathsSub: 'Standard Windows plugin directories stored with your profile',
    removePathTip: 'Remove path',
    addPathBtn: 'Add Path',
    libraryTitle: (count) => `Plugin Library (${count})`,
    librarySub: 'Enable, filter, or manage imported VST2, VST3, and AudioWorklet plugins',
    filterAll: 'ALL',
    filterPlaceholder: 'Filter imported plugins...',
    clearAllBtn: 'Clear All',
    emptyLibrary:
      'No plugins imported yet. Use "Import Plugin File(s)" or "Scan Local Folder..." on the left.',
    noMatch: 'No plugins match the current filter.',
    pluginEnabledTip: 'Plugin enabled',
    pluginBypassedTip: 'Plugin bypassed',
    removePluginTip: 'Remove plugin',
  },
  updates: {
    scheduleTitle: 'Automatic Update Schedule',
    scheduleSub: 'Choose how often Windows Audio Mixer checks for new releases',
    schedules: {
      startup: {
        label: 'Every Startup',
        description: 'Check automatically every time the mixer opens.',
      },
      daily: {
        label: 'Every Day',
        description: 'Check at most once every 24 hours.',
      },
      weekly: {
        label: 'Every Week',
        description: 'Check once every 7 days (recommended).',
      },
      monthly: {
        label: 'Every Month',
        description: 'Check once every 30 days.',
      },
      never: {
        label: 'Never',
        description: 'Disable automatic background update checks (manual checks still work).',
      },
    },
    channelTitle: 'Release Channel',
    channelDesc: 'Choose stable releases or include pre-release test builds.',
    stable: 'STABLE',
    prerelease: 'PRE-RELEASE',
    checkerTitle: 'Update Checker',
    checkingBadge: 'Checking...',
    availableBadge: (ver) => `v${ver} Available`,
    upToDateBadge: 'Up to Date',
    repositoryLabel: 'Repository:',
    installedVersion: 'INSTALLED VERSION',
    latestFound: 'LATEST FOUND',
    lastChecked: 'LAST CHECKED',
    nextScheduled: 'NEXT SCHEDULED',
    neverChecked: 'Never checked',
    disabledManual: 'Disabled (Manual only)',
    onNextStartup: 'On next app startup',
    scheduled: 'Scheduled',
    dueImmediately: 'Due immediately',
    dueNow: 'Due now',
    checkNowBtn: 'Check for Updates Now',
    checkingBtn: 'Checking for Updates...',
    clearHistoryBtn: 'Clear Check History',
    viewReleasesBtn: 'View Releases',
    historyCleared: 'Update check history cleared.',
    releaseNotesHeader: 'RELEASE NOTES & DETAILS',
    defaultNotes: (ver) =>
      `Windows Audio Mixer v${ver} — Real-time Web Audio router with 7-node per-input FX rack, parametric output EQ, interactive HW/BUS latency breakdown, adaptive frosted-glass theme, hotkeys/media keys, and VST2/VST3 library catalog.`,
    statusNewVersion: (ver) => `New version v${ver} is available.`,
    statusLatest: (ver) => `You are running the latest version (v${ver}).`,
    statusNewTag: (ver) => `New tag v${ver} found in repository.`,
    statusNoReleases: (ver) => `Up to date on v${ver} (no newer releases published).`,
    statusFailed: 'Update check could not reach the remote server.',
    notesReleaseFound: (channel, ver, repo) =>
      `Latest ${channel} release v${ver} found on GitHub (${repo}).`,
    notesTagFound: (ver) => `Latest repository tag: v${ver}.`,
    notesNoReleases: (ver) =>
      `No published GitHub releases found yet; local build v${ver} is current.`,
    notesNetworkError: 'Could not reach GitHub update server (offline or request blocked).',
  },
  license: {
    title: 'End-User Software License Agreement (MIT)',
    subtitle: (ver, repo) => `Windows Audio Mixer v${ver} · Source repository: ${repo}`,
    badge: 'MIT License',
    copyBtn: 'Copy License Text',
    copiedBtn: 'Copied!',
    permissions: 'PERMISSIONS',
    permissionsDesc: 'Commercial use, modification, distribution, and private use are permitted.',
    conditions: 'CONDITIONS',
    conditionsDesc: 'Include the original copyright notice and MIT permission notice in copies.',
    limitations: 'LIMITATIONS',
    limitationsDesc: 'Provided "as is" without warranty or liability for audio/hardware issues.',
    ackTitle: 'Acknowledge & Accept License Terms',
    acceptedOn: (dateStr) => `Accepted on ${dateStr}`,
    ackPrompt: 'Confirm you have read and agree to the MIT software license terms above.',
    acceptedBtn: 'Accepted ✓',
    acceptBtn: 'Accept License',
  },
  fxRack: {
    inputRouteTitle: (num, label) => `INPUT ${num} — ${label}`,
    outputEqTitle: (label) => `EQ - OUTPUT: ${label}`,
    copyMenuBtn: 'COPY...',
    copyMenuTip: 'Copy FX chain, EQ, or individual node settings between inputs',
    selectedNode: (name) => `Selected Node (${name})`,
    copyNodeSettings: (name) => `Copy ${name} settings`,
    pasteNodeHere: (name) => `Paste copied ${name} here`,
    applyNodeToAll: (name) => `Apply ${name} to all other inputs`,
    sendNodeTo: (name, target) => `Send ${name} → ${target}`,
    copyChainFrom: 'Copy Entire Chain From',
    fromPrefix: (label) => `← From ${label}`,
    applyChainTo: 'Apply Entire Chain To',
    applyChainToAll: 'Apply 7-Node FX + EQ to all inputs',
    toPrefix: (label) => `→ To ${label}`,
    noOtherInputsHint:
      'Add another input on the main mixer to copy chains across sources, or use COPY EQ / PASTE EQ to copy curves to Output buses.',
    bypass: 'BYPASS',
    bypShort: 'BYP',
    dragToReorder: 'Drag to reorder',
    removeNode: 'Remove node',
    addNode: '+ ADD NODE',
    dspUnit: 'ms DSP',
    display: 'DISPLAY',
    latencyLabel: 'Latency:',
    footerChainDelay: 'Chain DSP delay:',
    footerZeroLookahead: '(zero look-ahead)',
    footerAudioBlock: 'Audio block:',
    footerSamplesAt: (samples, khz) => `(${samples} samples @ ${khz} kHz)`,
    footerEstTotal: 'Est. total path:',
    footerInclIo: (ms) => ` (incl. ${ms} ms browser I/O)`,
    footerDeviceDependent: ' (browser device I/O dependent)',
    emptyRackBefore: 'No FX nodes in this input chain. Click ',
    emptyRackAfter: ' to add one.',
    sliderTooltip: (resetStr) => `Scroll to adjust · double-click to reset (${resetStr})`,
    center: 'Center',
    tiers: {
      beginner: { label: 'BEGINNER', sub: 'the essentials' },
      intermediate: { label: 'INTERMEDIATE', sub: 'more control' },
      advanced: { label: 'ADVANCED', sub: 'fine-tuning' },
    },
    nodes: {
      noise_suppression: {
        name: 'NOISE SUPPRESSION',
        shortName: 'NOISE SUPPRE...',
        description:
          'Reduces constant room noise, fan hum, and keyboard bleed while keeping your voice clear.',
        latencyNote:
          '0.0 ms DSP look-ahead (zero-latency envelope gate/expander; browser block adds ~10.7 ms)',
        params: {
          mix: {
            label: 'MIX',
            description:
              'Blends between the unprocessed signal (0%) and full noise suppression (100%).',
          },
          threshold: {
            label: 'THRESHOLD',
            description:
              'Level where the gate opens for speech. Set just above your quiet room noise floor.',
          },
          strength: {
            label: 'STRENGTH',
            description:
              'How deeply background noise is attenuated when you are not speaking (up to -60 dB).',
          },
          attack: {
            label: 'ATTACK',
            description:
              'How fast suppression opens when speech starts. Fast values prevent clipped word starts.',
          },
          release: {
            label: 'RELEASE',
            description:
              'How smoothly suppression closes after you stop speaking. Avoids abrupt cutoffs.',
          },
        },
      },
      gain: {
        name: 'GAIN',
        shortName: 'GAIN',
        description:
          'Adjusts channel volume, stereo balance, and polarity before dynamics processing.',
        latencyNote: '0.0 ms added delay (instant sample multiplication)',
        params: {
          gain: {
            label: 'GAIN',
            description:
              'Raises or lowers input volume before the rest of the chain. Leave headroom to avoid clipping.',
          },
          pan: {
            label: 'PAN',
            description: 'Places the signal between the left (L) and right (R) stereo channels.',
          },
          phaseInvert: {
            label: 'PHASE INVERT',
            description:
              'Flips signal polarity by 180°. Helpful to fix hollow cancellation with multiple microphones.',
            toggleLabels: ['Normal', 'Inverted'],
          },
        },
      },
      de_esser: {
        name: 'DE-ESSER',
        shortName: 'DE-ESSER',
        description:
          'Tames harsh high-frequency S, SH, and T sibilance without dulling the rest of your voice.',
        latencyNote: '0.0 ms added delay (minimum-phase biquad sidechain)',
        params: {
          threshold: {
            label: 'THRESHOLD',
            description:
              'Sibilance level where reduction begins. Lower values catch softer harsh sounds.',
          },
          range: {
            label: 'RANGE',
            description:
              'Maximum reduction allowed on sharp sounds so speech never sounds lispy.',
          },
          frequency: {
            label: 'FREQUENCY',
            description:
              'Center frequency of the harsh sibilance band to target (typically 5–8 kHz for speech).',
          },
          bandwidth: {
            label: 'BANDWIDTH',
            description:
              'Width of the detected frequency region. Narrower focuses on one whistle; wider softens more air.',
          },
          splitBand: {
            label: 'MODE',
            description:
              'Split-band ducks only the sibilant highs. Wide-band turns down the whole signal briefly.',
            toggleLabels: ['Wide-band', 'Split-band'],
          },
          ratio: {
            label: 'RATIO',
            description: 'Controls how aggressively sibilance above the threshold is reduced.',
          },
          attack: {
            label: 'ATTACK',
            description:
              'How quickly the de-esser catches sharp S bursts. Fast catches crisp consonants immediately.',
          },
          release: {
            label: 'RELEASE',
            description:
              'How quickly high frequencies return to normal after a sibilant sound ends.',
          },
        },
      },
      compressor: {
        name: 'COMPRESSOR',
        shortName: 'COMPRESSOR',
        description:
          'Evens out loud and quiet passages so speech stays steady, warm, and intelligible.',
        latencyNote: '0.0 ms added delay (zero-look-ahead soft-knee detector)',
        params: {
          threshold: {
            label: 'THRESHOLD',
            description: 'Level where compression starts reducing loud peaks.',
          },
          ratio: {
            label: 'RATIO',
            description:
              'Strength of compression above threshold (e.g., 3:1 turns a 3 dB spike into 1 dB).',
          },
          attack: {
            label: 'ATTACK',
            description:
              'How quickly compression engages on loud sounds. Slower keeps natural punch.',
          },
          release: {
            label: 'RELEASE',
            description:
              'How fast gain recovers after a loud peak passes. Too fast can pump; too slow dulls energy.',
          },
          knee: {
            label: 'KNEE',
            description:
              'Softens the transition into compression. Higher values sound smoother and more transparent.',
          },
          makeup: {
            label: 'MAKEUP GAIN',
            description: 'Brings overall level back up after peaks have been compressed.',
          },
          scHp: {
            label: 'SIDECHAIN HP',
            description:
              'Ignores low-end rumble below this frequency when triggering compression.',
          },
          scLp: {
            label: 'SIDECHAIN LP',
            description: 'Ignores bright hiss above this frequency when triggering compression.',
          },
        },
      },
      limiter: {
        name: 'LIMITER',
        shortName: 'LIMITER',
        description:
          'Safety ceiling that catches sudden shouts or spikes so the output never clips.',
        latencyNote: '0.0 ms added delay (instant zero-look-ahead peak limiter)',
        params: {
          ceiling: {
            label: 'CEILING',
            description:
              'Hard upper limit that output audio cannot exceed. -1.0 to -2.5 dB avoids clipping.',
          },
          release: {
            label: 'RELEASE',
            description:
              'How quickly the limiter lets go once peaks drop back below the ceiling.',
          },
          attack: {
            label: 'ATTACK',
            description:
              'Response speed on sudden peaks. Lower values clamp transients tighter.',
          },
        },
      },
      transient: {
        name: 'TRANSIENT SHAPER',
        shortName: 'TRANSIENT',
        description:
          'Independently boosts or softens word starts (attack) and trailing body (sustain).',
        latencyNote: '0.0 ms added delay (dual-envelope fast/slow detector)',
        params: {
          attack: {
            label: 'ATTACK',
            description:
              'Positive adds crispness and punch to consonant starts; negative softens sharp hits.',
          },
          sustain: {
            label: 'SUSTAIN',
            description:
              'Positive brings up room body and tail; negative tightens speech and reduces echo.',
          },
          mix: {
            label: 'MIX',
            description:
              'Blends between the dry original signal (0%) and the shaped signal (100%).',
          },
          sensitivity: {
            label: 'SENSITIVITY',
            description:
              'How easily sudden level rises are classified as starts (transients) versus body.',
          },
        },
      },
      eq: {
        name: 'EQ',
        shortName: 'EQ',
        description:
          'Multi-band parametric equalizer for cutting mud, taming resonances, and adding clarity.',
        latencyNote: '0.0 ms added delay (minimum-phase RBJ biquad filters)',
        params: {},
      },
      chorus: {
        name: 'CHORUS',
        shortName: 'CHORUS',
        description:
          'Lush stereo doubling using gently modulated delay lines for richer vocals and instruments.',
        latencyNote: '0.0 ms added delay (dual-phase modulated stereo delay)',
        params: {
          mix: { label: 'MIX', description: 'Blends between the dry signal (0%) and full stereo chorus voices (100%).' },
          rate: { label: 'RATE', description: 'Speed of the LFO pitch shimmer modulation.' },
          depth: { label: 'DEPTH', description: 'Intensity of the modulated pitch detune sweep.' },
          delay: { label: 'DELAY', description: 'Base offset time between the dry voice and chorus voices.' },
          spread: { label: 'STEREO SPREAD', description: 'Phase offset between left and right modulation for wider motion.' },
          feedback: { label: 'FEEDBACK', description: 'Feeds chorus output back into the delay lines for thicker shimmer.' },
        },
      },
      flanger: {
        name: 'FLANGER',
        shortName: 'FLANGER',
        description:
          'Sweeping jet-like comb filtering created by ultra-short modulated stereo delays.',
        latencyNote: '0.0 ms added delay (short modulated comb delay line)',
        params: {
          mix: { label: 'MIX', description: 'Balance between dry audio and the swept flanger comb notches.' },
          rate: { label: 'RATE', description: 'Speed of the sweeping flange motion.' },
          depth: { label: 'DEPTH', description: 'Sweep width across the comb-filter harmonics.' },
          feedback: { label: 'FEEDBACK', description: 'Resonance intensity. Negative values produce a hollow inverted sweep.' },
          delay: { label: 'DELAY', description: 'Center delay time that sets the tonal character of the comb sweep.' },
          spread: { label: 'STEREO SPREAD', description: 'Separates left and right LFO phase for stereo swirling movement.' },
        },
      },
      phaser: {
        name: 'PHASER',
        shortName: 'PHASER',
        description:
          'Smooth swirling phase notches swept across the spectrum via cascaded allpass stages.',
        latencyNote: '0.0 ms added delay (cascaded first-order allpass network)',
        params: {
          mix: { label: 'MIX', description: 'Mixes dry audio with the phase-shifted signal to create notch cancellation.' },
          rate: { label: 'RATE', description: 'Sweep speed of the moving phase notches.' },
          depth: { label: 'DEPTH', description: 'How far the allpass notches travel across the frequency range.' },
          baseFreq: { label: 'BASE FREQ', description: 'Anchor frequency for the sweeping phaser center.' },
          feedback: { label: 'FEEDBACK', description: 'Emphasizes the peaks around each notch for a stronger vocal swoosh.' },
          stages: { label: 'STAGES', description: 'Number of cascaded allpass stages (2 = subtle, 4 = classic, 6 = deep).' },
        },
      },
      stereo_imager: {
        name: 'STEREO IMAGER',
        shortName: 'ST. IMAGER',
        description:
          'Precision Mid/Side width control, balance, and mono-bass anchor for clean stereo mixes.',
        latencyNote: '0.0 ms added delay (zero-latency Mid/Side matrix)',
        params: {
          width: { label: 'WIDTH', description: '0% collapses to mono, 100% is neutral stereo, and 200% doubles side energy.' },
          monoBass: { label: 'MONO BASS', description: 'Centers low frequencies below this cutoff so bass stays tight and punchy.' },
          balance: { label: 'BALANCE', description: 'Tilts the stereo field gently toward the left or right channel.' },
          midGain: { label: 'MID GAIN', description: 'Adjusts the centered (mono) portion of the mix independently.' },
          sideGain: { label: 'SIDE GAIN', description: 'Adjusts the stereo side difference energy independently.' },
        },
      },
      widener: {
        name: 'WIDENER',
        shortName: 'WIDENER',
        description:
          'Expands mono or narrow sources into a wide spacious image using Haas micro-delay.',
        latencyNote: '0.0 ms added delay (micro-delay Haas stereo spreader)',
        params: {
          amount: { label: 'WIDTH', description: 'Expands perceived left-to-right stereo spaciousness.' },
          mix: { label: 'MIX', description: 'Blends between dry original signal and widened stereo output.' },
          haasMs: { label: 'HAAS DELAY', description: 'Micro-delay on the right channel creating natural psychoacoustic width.' },
          sideGain: { label: 'SIDE BOOST', description: 'Extra gain trim applied only to the widened side channel.' },
        },
      },
    },
  },
  fxViz: {
    voice: 'VOICE',
    noiseRemoved: 'NOISE REMOVED',
    noiseLatencyLine: (mix, blockMs) => `0.0 ms DSP · Mix ${mix}% · ~${blockMs} ms block`,
    detect: 'DETECT',
    range: 'RANGE',
    thr: 'THR',
    gr: 'GR',
    deessing: 'DE-ESSING',
    quiet: 'QUIET',
    listen: 'LISTEN',
    delta: 'DELTA',
    compressing: 'COMPRESSING',
    passing: 'PASSING',
    detectionBand: 'DETECTION BAND',
    limiting: 'LIMITING',
    clear: 'CLEAR',
    ceil: 'CEIL',
    onsetSplit: 'ONSET SPLIT',
    liveEnvelopeSub: 'live envelope and word-start detection',
    idleEnvelopeSub: 'the block at the bottom shows the onset portion of each word',
    active: 'ACTIVE',
    neutral: 'NEUTRAL',
    loudest: 'loudest',
    same: 'same',
    allBody: 'all body',
    setForStarts: 'set for starts',
    setForBody: 'set for the body',
    timeAxis0: 'time, 0s',
    countedAsStart: 'counted as a start',
    onTheStarts: 'on the starts',
    onTheBody: 'on the body',
    ofTheWord: 'of the word',
    onsetPct: (pct) => `Onset ${pct}%`,
    sensitivityLabel: 'SENSITIVITY',
    gentle: 'gentle',
    sensitive: 'sensitive',
    middling: 'middling',
    attackLabel: 'ATTACK',
    sustainLabel: 'SUSTAIN',
    mixSuffix: (pct) => `${pct}% mix`,
  },
  eq: {
    bypass: 'BYPASS',
    reset: 'RESET',
    copyEq: 'COPY EQ',
    copyEqTip: 'Copy EQ curve & bands to clipboard',
    pasteEq: 'PASTE EQ',
    pasteEqTip: 'Paste copied EQ curve here',
    pasteEqDisabledTip: 'Copy an EQ first',
    hint: 'Drag or scroll sliders · double-click to reset · scroll wheel on point for Q',
    bandTitle: (n) => `BAND ${n}`,
    removeBandTip: 'Remove band',
    freq: 'FREQ',
    gain: 'GAIN',
    q: 'Q',
    addBand: '+ ADD BAND',
    tipPrefix: 'Tip:',
    tipBody:
      'Start with a High Pass around 80–120 Hz to cut rumble, gently dip boxiness near 250–500 Hz, and add a subtle High Shelf above 6 kHz for vocal clarity.',
    kinds: {
      [EqKind.Peak]: 'PEAK',
      [EqKind.LowShelf]: 'LOW SHELF',
      [EqKind.HighShelf]: 'HIGH SHELF',
      [EqKind.LowPass]: 'LOW PASS',
      [EqKind.HighPass]: 'HIGH PASS',
      [EqKind.Notch]: 'NOTCH',
    },
  },
};
