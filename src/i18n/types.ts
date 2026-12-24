/**
 * Internationalization types and supported language definitions.
 */
import type { EqKind } from '../audio/eq';
import type { FxNodeKind, ParamTier } from '../audio/fx';
import type { HotkeyActionId } from '../hotkeys';
import type { UpdateCheckSchedule, UiPresetId } from '../settings';

export type AppLanguage = 'en' | 'fr' | 'es' | 'hu' | 'de' | 'zh' | 'ja';

export interface LanguageOption {
  id: AppLanguage;
  nativeName: string;
  englishName: string;
  codeBadge: string;
  description: string;
}

export const LANGUAGE_OPTIONS: LanguageOption[] = [
  {
    id: 'en',
    nativeName: 'English',
    englishName: 'English',
    codeBadge: 'EN',
    description: 'Default English interface and DSP parameter descriptions.',
  },
  {
    id: 'fr',
    nativeName: 'Français',
    englishName: 'French',
    codeBadge: 'FR',
    description: 'Interface complète en français et descriptions des effets.',
  },
  {
    id: 'es',
    nativeName: 'Español',
    englishName: 'Spanish',
    codeBadge: 'ES',
    description: 'Interfaz completa en español y guía de efectos DSP.',
  },
  {
    id: 'hu',
    nativeName: 'Magyar',
    englishName: 'Hungarian',
    codeBadge: 'HU',
    description: 'Teljes magyar nyelvű felület és effekt leírások.',
  },
  {
    id: 'de',
    nativeName: 'Deutsch',
    englishName: 'German',
    codeBadge: 'DE',
    description: 'Vollständige deutsche Oberfläche und DSP-Erklärungen.',
  },
  {
    id: 'zh',
    nativeName: '简体中文',
    englishName: 'Chinese (Simplified)',
    codeBadge: 'ZH',
    description: '完整的简体中文界面与音频效果说明。',
  },
  {
    id: 'ja',
    nativeName: '日本語',
    englishName: 'Japanese',
    codeBadge: 'JA',
    description: '完全な日本語インターフェースとエフェクト解説。',
  },
];

export interface FxNodeTranslation {
  name: string;
  shortName: string;
  description: string;
  latencyNote: string;
  params: Record<
    string,
    {
      label: string;
      description: string;
      toggleLabels?: [string, string];
    }
  >;
}

export interface TranslationDict {
  localeTag: string;
  tabs: {
    mixer: string;
    windows: string;
    settings: string;
  };
  theme: {
    button: string;
    buttonTitle: string;
    backgroundMode: string;
    modes: Record<'auto' | 'dark' | 'light', string>;
    adoptTint: string;
    customTintTitle: string;
    glassOpacity: string;
    backdropBlur: string;
    resetTheme: string;
    presets: Record<string, string>;
  };
  cornerClose: {
    minimizeTip: string;
    stopTip: string;
  };
  startup: {
    autoStartingIn: string;
    startNow: string;
    cancel: string;
  };
  telemetry: {
    audioEngine: string;
    running: string;
    stopped: string;
    sampleRateBlock: string;
    smp: string;
    activeIoFx: string;
    inUnit: string;
    outUnit: string;
    fxUnit: string;
    fxDspDelay: string;
    estTotalLatency: string;
    blkUnit: string;
    masterPeak: string;
  };
  latencyBar: {
    starting: string;
    online: string;
    offline: string;
    hwBtn: string;
    busBtn: string;
    hwTitleAttr: string;
    busTitleAttr: string;
    onlineTip: string;
    offlineTip: string;
    hwPopTitle: string;
    busPopTitle: string;
    total: string;
    mixerEngine: string;
    audioIoHw: string;
    yourEffects: string;
    potentialWithBypassed: string;
    audioDriverOutput: string;
    downstreamApp: string;
    hwPopDesc: (blockSize: number, maxFxMs: string) => string;
    busPopDesc: string;
  };
  mixer: {
    start: string;
    stop: string;
    addInput: string;
    addOutput: string;
    addInputTip: string;
    addOutputTip: string;
    feedbackWarning: string;
    signalPath: string;
    sliderHint: string;
    noInputsTitle: string;
    noInputsDesc: string;
    noOutputsTitle: string;
    noOutputsDesc: string;
    inputTitle: (n: number) => string;
    outputTitle: (n: number) => string;
    outputNamePlaceholder: (n: number) => string;
    deleteInputTip: string;
    deleteOutputTip: string;
    unassignedOutput: string;
    virtualBus: string;
    selectSinkTip: string;
    renameBusTip: string;
    copyBtn: string;
    copyBtnTip: string;
    clipboardInput: (n: number) => string;
    copyAllChain: string;
    pasteAllChain: string;
    pasteEqOnly: string;
    copyFromSource: string;
    inShort: (n: number) => string;
    allShort: string;
    fxShort: string;
    eqShort: string;
    applyToOthers: string;
    allFxGain: string;
    eqOnly: string;
    peak: string;
    dsp: string;
    chain: string;
    outStat: string;
    on: string;
    byp: string;
    muteShort: string;
    fxRack: string;
    pasteEq: string;
    pasteEqTip: string;
    deviceFallbacks: {
      defaultMic: string;
      defaultSpeaker: string;
      testSignal: string;
    };
  };
  windowsTab: {
    notice: string;
    masterVolume: string;
    microphone: string;
    mute: string;
  };
  trayDock: {
    title: string;
    doubleClickTip: string;
    startingIn: (sec: number) => string;
    running: string;
    stopped: string;
    start: string;
    stop: string;
    mute: string;
    unmute: string;
    restore: string;
  };
  settings: {
    subTabs: {
      general: string;
      vst: string;
      updates: string;
      license: string;
    };
    languageCard: {
      title: string;
      subtitle: string;
      currentLabel: string;
      scrollHint: string;
    };
    startupCard: {
      title: string;
      subtitle: string;
      launchOnStartup: string;
      launchOnStartupDesc: string;
      autoStartEngine: string;
      autoStartEngineDesc: string;
      startupDelay: string;
      instant: string;
      startupDelayDesc: string;
      minimizeToTrayOnClose: string;
      minimizeToTrayOnCloseDesc: string;
      startMinimizedToTray: string;
      startMinimizedToTrayDesc: string;
      minimizeNow: string;
    };
    uiCard: {
      title: string;
      customBadge: string;
      subtitle: string;
      zoomTitle: string;
      zoomDesc: string;
      zoomSliderTip: string;
      presets: Record<Exclude<UiPresetId, 'custom'>, { name: string; description: string }>;
    };
    hotkeysCard: {
      title: string;
      subtitle: string;
      lastPrefix: string;
      enableHotkeys: string;
      enableHotkeysDesc: string;
      mediaSession: string;
      mediaSessionDesc: string;
      mediaTag: string;
      unbound: string;
      record: string;
      pressKey: string;
      mediaKeyPlaceholder: string;
      mediaKeyTitle: string;
      clearHotkey: string;
      tipPrefix: string;
      tipBody: string;
      resetDefaults: string;
      resetFeedback: string;
      boundFeedback: (binding: string) => string;
      actions: Record<HotkeyActionId, { label: string; description: string }>;
      mediaPresets: Record<string, string>;
      mediaPlayLabel: string;
      mediaPauseLabel: string;
      mediaStopLabel: string;
    };
    interfaceCard: {
      title: string;
      subtitle: string;
      showTelemetryBar: string;
      showTelemetryBarDesc: string;
      showSignalPath: string;
      showSignalPathDesc: string;
      compactStrips: string;
      compactStripsDesc: string;
      showPeakHold: string;
      showPeakHoldDesc: string;
      persistMixerSetup: string;
      persistMixerSetupDesc: string;
    };
    maintenanceCard: {
      title: string;
      subtitle: string;
      scrollWheel: string;
      scrollWheelDesc: string;
      doubleClick: string;
      doubleClickDesc: string;
      copyPaste: string;
      copyPasteDesc: string;
      windowEdges: string;
      windowEdgesDesc: string;
      resetSettingsBtn: string;
      clearSetupBtn: string;
      resetSettingsFeedback: string;
      clearSetupFeedback: string;
    };
  };
  vst: {
    notice: string;
    importTitle: string;
    importSub: string;
    dropTitle: string;
    dropDesc: string;
    importFilesBtn: string;
    scanFolderBtn: string;
    sourceDrop: string;
    sourcePicker: string;
    sourceFolder: string;
    importedSummary: (count: number, source: string) => string;
    noSupportedSummary: (source: string) => string;
    alreadyInLibSummary: (source: string) => string;
    clearedSummary: string;
    searchPathsTitle: string;
    searchPathsSub: string;
    removePathTip: string;
    addPathBtn: string;
    libraryTitle: (count: number) => string;
    librarySub: string;
    filterAll: string;
    filterPlaceholder: string;
    clearAllBtn: string;
    emptyLibrary: string;
    noMatch: string;
    pluginEnabledTip: string;
    pluginBypassedTip: string;
    removePluginTip: string;
  };
  updates: {
    scheduleTitle: string;
    scheduleSub: string;
    schedules: Record<UpdateCheckSchedule, { label: string; description: string }>;
    channelTitle: string;
    channelDesc: string;
    stable: string;
    prerelease: string;
    checkerTitle: string;
    checkingBadge: string;
    availableBadge: (ver: string) => string;
    upToDateBadge: string;
    repositoryLabel: string;
    installedVersion: string;
    latestFound: string;
    lastChecked: string;
    nextScheduled: string;
    neverChecked: string;
    disabledManual: string;
    onNextStartup: string;
    scheduled: string;
    dueImmediately: string;
    dueNow: string;
    checkNowBtn: string;
    checkingBtn: string;
    clearHistoryBtn: string;
    viewReleasesBtn: string;
    historyCleared: string;
    releaseNotesHeader: string;
    defaultNotes: (ver: string) => string;
    statusNewVersion: (ver: string) => string;
    statusLatest: (ver: string) => string;
    statusNewTag: (ver: string) => string;
    statusNoReleases: (ver: string) => string;
    statusFailed: string;
    notesReleaseFound: (channel: string, ver: string, repo: string) => string;
    notesTagFound: (ver: string) => string;
    notesNoReleases: (ver: string) => string;
    notesNetworkError: string;
  };
  license: {
    title: string;
    subtitle: (ver: string, repo: string) => string;
    badge: string;
    copyBtn: string;
    copiedBtn: string;
    permissions: string;
    permissionsDesc: string;
    conditions: string;
    conditionsDesc: string;
    limitations: string;
    limitationsDesc: string;
    ackTitle: string;
    acceptedOn: (dateStr: string) => string;
    ackPrompt: string;
    acceptedBtn: string;
    acceptBtn: string;
  };
  fxRack: {
    inputRouteTitle: (num: number, label: string) => string;
    outputEqTitle: (label: string) => string;
    copyMenuBtn: string;
    copyMenuTip: string;
    selectedNode: (name: string) => string;
    copyNodeSettings: (name: string) => string;
    pasteNodeHere: (name: string) => string;
    applyNodeToAll: (name: string) => string;
    sendNodeTo: (name: string, target: string) => string;
    copyChainFrom: string;
    fromPrefix: (label: string) => string;
    applyChainTo: string;
    applyChainToAll: string;
    toPrefix: (label: string) => string;
    noOtherInputsHint: string;
    bypass: string;
    bypShort: string;
    dragToReorder: string;
    removeNode: string;
    addNode: string;
    dspUnit: string;
    display: string;
    latencyLabel: string;
    footerChainDelay: string;
    footerZeroLookahead: string;
    footerAudioBlock: string;
    footerSamplesAt: (samples: number, khz: string) => string;
    footerEstTotal: string;
    footerInclIo: (ms: string) => string;
    footerDeviceDependent: string;
    emptyRackBefore: string;
    emptyRackAfter: string;
    sliderTooltip: (resetStr: string) => string;
    center: string;
    tiers: Record<ParamTier, { label: string; sub: string }>;
    nodes: Record<FxNodeKind, FxNodeTranslation>;
  };
  fxViz: {
    voice: string;
    noiseRemoved: string;
    noiseLatencyLine: (mix: string, blockMs: string) => string;
    detect: string;
    range: string;
    thr: string;
    gr: string;
    deessing: string;
    quiet: string;
    listen: string;
    delta: string;
    compressing: string;
    passing: string;
    detectionBand: string;
    limiting: string;
    clear: string;
    ceil: string;
    onsetSplit: string;
    liveEnvelopeSub: string;
    idleEnvelopeSub: string;
    active: string;
    neutral: string;
    loudest: string;
    same: string;
    allBody: string;
    setForStarts: string;
    setForBody: string;
    timeAxis0: string;
    countedAsStart: string;
    onTheStarts: string;
    onTheBody: string;
    ofTheWord: string;
    onsetPct: (pct: number) => string;
    sensitivityLabel: string;
    gentle: string;
    sensitive: string;
    middling: string;
    attackLabel: string;
    sustainLabel: string;
    mixSuffix: (pct: number) => string;
  };
  eq: {
    bypass: string;
    reset: string;
    copyEq: string;
    copyEqTip: string;
    pasteEq: string;
    pasteEqTip: string;
    pasteEqDisabledTip: string;
    hint: string;
    bandTitle: (n: number) => string;
    removeBandTip: string;
    freq: string;
    gain: string;
    q: string;
    addBand: string;
    tipPrefix: string;
    tipBody: string;
    kinds: Record<EqKind, string>;
  };
}
