import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  AudioDevice,
  AudioEngine,
  Bus,
  DEFAULT_INPUT_ID,
  DEFAULT_OUTPUT_ID,
  emptyStatus,
  EngineStatus,
  getVirtualSourceBusId,
  isVirtualInputId,
  listAudioDevices,
  MixerSetup,
  Route,
  VIRTUAL_BUS_PREFIX,
  VIRTUAL_INPUT_ID,
  VIRTUAL_OUTPUT_ID,
} from './audio/audioEngine';
import { toDb } from './audio/dsp';
import { cloneEq, defaultEq, EqConfig } from './audio/eq';
import {
  cloneFxNode,
  cloneFxNodes,
  computeChainDspLatencyMs,
  defaultFxNodes,
  FxNode,
  FxNodeKind,
} from './audio/fx';
import { DbStrip } from './components/DbStrip';
import { EqEditorPanel } from './components/EqEditorPanel';
import { FloatingWindow } from './components/FloatingWindow';
import { FxRackWindow } from './components/FxRackWindow';
import { LatencyStatusBar } from './components/LatencyStatusBar';
import { LicensePanel } from './components/LicensePanel';
import { RangeSlider } from './components/RangeSlider';
import {
  compareSemver,
  performUpdateCheck,
  UpdateCheckerPanel,
} from './components/UpdateCheckerPanel';
import { VstImportPanel } from './components/VstImportPanel';
import {
  desktopHideToTray,
  desktopIsMaximized,
  desktopMinimize,
  desktopQuit,
  desktopStartDragging,
  desktopToggleMaximize,
  isDesktopApp,
} from './desktop';
import {
  DEFAULT_HOTKEYS,
  formatBindingDisplay,
  formatHotkeyFromEvent,
  HOTKEY_ACTIONS,
  HotkeyActionId,
  isMediaKeyBinding,
  matchesHotkey,
  MEDIA_KEY_PRESETS,
} from './hotkeys';
import {
  applyLanguageToDocument,
  getTranslations,
  I18nProvider,
  LANGUAGE_OPTIONS,
  translateDeviceLabel,
} from './i18n';
import {
  APP_VERSION,
  AppSettings,
  applyUiZoomToDocument,
  clampUiZoom,
  clearSavedMixerSetup,
  DEFAULT_APP_SETTINGS,
  loadAppSettings,
  loadSavedMixerSetup,
  loadVstLibrary,
  saveAppSettings,
  saveMixerSetup,
  saveVstLibrary,
  shouldRunScheduledUpdateCheck,
  UI_PRESETS,
  UiPresetDef,
  VstLibraryState,
} from './settings';
import {
  applyThemeToDocument,
  DEFAULT_THEME,
  loadThemeSettings,
  saveThemeSettings,
  THEME_PRESETS,
  ThemeMode,
  ThemeSettings,
} from './theme';

let routeCounter = 1;
let busCounter = 1;

function createRoute(
  inputs: AudioDevice[],
  outputs: AudioDevice[],
  targetBus?: { id: string; label: string } | null,
): Route {
  const firstIn = inputs[0] ?? { id: DEFAULT_INPUT_ID, label: 'Default Microphone' };
  const fallbackOut = outputs[0] ?? { id: DEFAULT_OUTPUT_ID, label: 'Default Speaker' };
  const outputId = targetBus !== undefined ? (targetBus?.id ?? '') : fallbackOut.id;
  const outputLabel = targetBus !== undefined ? (targetBus?.label ?? 'Unassigned') : fallbackOut.label;
  return {
    id: `route_${Date.now().toString(36)}_${routeCounter++}`,
    inputId: firstIn.id,
    inputLabel: firstIn.label,
    outputId,
    outputLabel,
    gainDb: 0,
    mute: false,
    useFx: true,
    fxNodes: defaultFxNodes(),
  };
}

function createBusEntry(id: string, label: string, deviceId: string): Bus {
  return {
    id,
    label,
    deviceId,
    gainDb: 0,
    eq: defaultEq(),
    mute: false,
  };
}

function createDefaultSetup(inputs: AudioDevice[], outputs: AudioDevice[]): MixerSetup {
  const firstOut = outputs[0] ?? { id: DEFAULT_OUTPUT_ID, label: 'Default Speaker' };
  const defaultBus = createBusEntry(DEFAULT_OUTPUT_ID, firstOut.label, firstOut.id);
  return {
    routes: [createRoute(inputs, outputs, { id: DEFAULT_OUTPUT_ID, label: defaultBus.label ?? firstOut.label })],
    buses: {
      [DEFAULT_OUTPUT_ID]: defaultBus,
    },
  };
}

function normalizeSetup(raw: MixerSetup): MixerSetup {
  const buses: Record<string, Bus> = {};
  for (const [id, bus] of Object.entries(raw.buses ?? {})) {
    buses[id] = {
      ...bus,
      id: bus.id ?? id,
      label: bus.label ?? (id === DEFAULT_OUTPUT_ID ? 'Default Speaker' : id),
      deviceId: bus.deviceId ?? id,
      mute: Boolean(bus.mute),
    };
  }
  for (const r of raw.routes ?? []) {
    if (r.outputId && !buses[r.outputId]) {
      buses[r.outputId] = createBusEntry(
        r.outputId,
        r.outputLabel || r.outputId,
        r.outputId,
      );
    }
  }
  return {
    routes: Array.isArray(raw.routes) ? raw.routes : [],
    buses,
  };
}

type MainTab = 'mixer' | 'windows' | 'settings';
type SettingsSubTab = 'general' | 'vst' | 'updates' | 'license';

export const App: React.FC = () => {
  const [activeTab, setActiveTab] = useState<MainTab>('mixer');
  const [settingsSubTab, setSettingsSubTab] = useState<SettingsSubTab>('general');
  const [appSettings, setAppSettings] = useState<AppSettings>(loadAppSettings);
  const t = useMemo(() => getTranslations(appSettings.language), [appSettings.language]);
  const tRef = useRef(t);
  tRef.current = t;
  const [checkingUpdates, setCheckingUpdates] = useState(false);
  const [updateStatusMessage, setUpdateStatusMessage] = useState<string | null>(null);
  const [vstLibrary, setVstLibrary] = useState<VstLibraryState>(loadVstLibrary);
  const [recordingHotkeyAction, setRecordingHotkeyAction] = useState<HotkeyActionId | null>(null);
  const [lastTriggeredHotkey, setLastTriggeredHotkey] = useState<string | null>(null);
  const isDesktop = useMemo(() => isDesktopApp(), []);
  const [windowMaximized, setWindowMaximized] = useState(false);
  const [contextMenu, setContextMenu] = useState<{ x: number; y: number } | null>(null);
  const [channelModal, setChannelModal] = useState<{
    kind: 'input' | 'output';
    mode: 'hardware' | 'virtual';
    name: string;
    deviceId: string;
    outputBusId: string;
  } | null>(null);
  const [minimizedToTray, setMinimizedToTray] = useState<boolean>(() => {
    const initial = loadAppSettings();
    return initial.startMinimizedToTray && initial.minimizeToTrayOnClose;
  });
  const [startupCountdown, setStartupCountdown] = useState<number | null>(null);
  const [settingsFeedback, setSettingsFeedback] = useState<string | null>(null);

  const [inputs, setInputs] = useState<AudioDevice[]>([
    { id: DEFAULT_INPUT_ID, label: 'Default Microphone' },
  ]);
  const [outputs, setOutputs] = useState<AudioDevice[]>([
    { id: DEFAULT_OUTPUT_ID, label: 'Default Speaker' },
  ]);

  const [setup, setSetup] = useState<MixerSetup>(() => {
    const initialSettings = loadAppSettings();
    if (initialSettings.persistMixerSetup) {
      const saved = loadSavedMixerSetup();
      if (saved) return normalizeSetup(saved);
    }
    return createDefaultSetup([], []);
  });
  const setupRef = useRef<MixerSetup>(setup);
  setupRef.current = setup;

  const [running, setRunning] = useState(false);
  const [status, setStatus] = useState<EngineStatus>(emptyStatus);

  // Unified FX & EQ rack state keyed by stable route ID
  const [fxRackState, setFxRackState] = useState<{
    routeId: string;
    selectedNodeId: string | null;
  } | null>(null);

  // Separate EQ window for output buses
  const [outputEqTarget, setOutputEqTarget] = useState<{ id: string; label: string } | null>(null);

  // Shared EQ & chain clipboards for copying between any input or output sources
  const [copiedEq, setCopiedEq] = useState<EqConfig | null>(null);
  const [copiedRouteChain, setCopiedRouteChain] = useState<{
    fxNodes: FxNode[];
    useFx: boolean;
    gainDb: number;
  } | null>(null);
  const [openCopyRouteId, setOpenCopyRouteId] = useState<string | null>(null);

  const [viewportH, setViewportH] = useState<number>(() => window.innerHeight);

  // Adaptive frosted-glass theme settings
  const [theme, setTheme] = useState<ThemeSettings>(loadThemeSettings);
  const [showThemeMenu, setShowThemeMenu] = useState(false);
  const themeWrapRef = useRef<HTMLDivElement | null>(null);

  // Live Web Audio session controls for the system volumes tab
  const [masterVol, setMasterVol] = useState(1);
  const [masterMute, setMasterMute] = useState(false);
  const [micVol, setMicVol] = useState(1);
  const [micMute, setMicMute] = useState(false);

  const engineRef = useRef<AudioEngine | null>(null);
  const sessionControlsRef = useRef({ masterVol, masterMute, micVol, micMute });
  sessionControlsRef.current = { masterVol, masterMute, micVol, micMute };

  // Persist app settings and apply UI zoom & document language
  useEffect(() => {
    saveAppSettings(appSettings);
    applyUiZoomToDocument(appSettings.uiZoom);
    applyLanguageToDocument(appSettings.language);
    window.dispatchEvent(new Event('resize'));
  }, [appSettings]);

  // Persist VST2 / VST3 plugin library
  useEffect(() => {
    saveVstLibrary(vstLibrary);
  }, [vstLibrary]);

  // Persist mixer setup with a short debounce when enabled
  useEffect(() => {
    if (!appSettings.persistMixerSetup) return;
    const timer = window.setTimeout(() => {
      saveMixerSetup(setup);
    }, 250);
    return () => window.clearTimeout(timer);
  }, [setup, appSettings.persistMixerSetup]);

  // Apply adaptive theme CSS variables and subscribe to OS color scheme changes
  useEffect(() => {
    applyThemeToDocument(theme);
    saveThemeSettings(theme);

    if (theme.mode !== 'auto' || !window.matchMedia) return;
    const mq = window.matchMedia('(prefers-color-scheme: light)');
    const onSchemeChange = () => applyThemeToDocument(theme);
    mq.addEventListener('change', onSchemeChange);
    return () => mq.removeEventListener('change', onSchemeChange);
  }, [theme]);

  // Close open popovers on outside click or Escape
  useEffect(() => {
    if (!showThemeMenu && !openCopyRouteId) return;
    const onPointerDown = (e: PointerEvent) => {
      const target = e.target as HTMLElement;
      if (showThemeMenu && themeWrapRef.current && !themeWrapRef.current.contains(target)) {
        setShowThemeMenu(false);
      }
      if (openCopyRouteId && !target.closest('[data-strip-copy-wrap]')) {
        setOpenCopyRouteId(null);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        setShowThemeMenu(false);
        setOpenCopyRouteId(null);
      }
    };
    window.addEventListener('pointerdown', onPointerDown);
    window.addEventListener('keydown', onKeyDown);
    return () => {
      window.removeEventListener('pointerdown', onPointerDown);
      window.removeEventListener('keydown', onKeyDown);
    };
  }, [showThemeMenu, openCopyRouteId]);

  // Enumerate devices on mount, watch for hot-plug changes, and track viewport height
  useEffect(() => {
    let active = true;
    const refreshDevices = () => {
      void listAudioDevices().then((devs) => {
        if (!active) return;
        setInputs(devs.inputs);
        setOutputs(devs.outputs);
        setSetup((prev) => {
          const firstIn = devs.inputs[0];
          const firstOut = devs.outputs[0];
          let changed = false;

          const nextRoutes = prev.routes.map((r) => {
            if (r.inputId === DEFAULT_INPUT_ID && firstIn && firstIn.id !== DEFAULT_INPUT_ID) {
              changed = true;
              return { ...r, inputId: firstIn.id, inputLabel: firstIn.label };
            }
            return r;
          });

          const nextBuses = { ...prev.buses };
          const defaultBus = nextBuses[DEFAULT_OUTPUT_ID];
          if (defaultBus && defaultBus.deviceId === DEFAULT_OUTPUT_ID && firstOut && firstOut.id !== DEFAULT_OUTPUT_ID) {
            changed = true;
            nextBuses[DEFAULT_OUTPUT_ID] = {
              ...defaultBus,
              deviceId: firstOut.id,
              label:
                defaultBus.label === 'Default Speaker' ? firstOut.label : defaultBus.label,
            };
          }

          return changed ? { ...prev, routes: nextRoutes, buses: nextBuses } : prev;
        });
      });
    };

    refreshDevices();
    const mediaDevices = navigator.mediaDevices;
    mediaDevices?.addEventListener?.('devicechange', refreshDevices);

    const onResize = () => setViewportH(window.innerHeight);
    window.addEventListener('resize', onResize);

    return () => {
      active = false;
      mediaDevices?.removeEventListener?.('devicechange', refreshDevices);
      window.removeEventListener('resize', onResize);
      engineRef.current?.stop();
    };
  }, []);

  useEffect(() => {
    engineRef.current?.setSessionControls(masterVol, masterMute, micVol, micMute);
  }, [masterVol, masterMute, micVol, micMute]);

  const usedBuses = useMemo(() => {
    return Object.entries(setup.buses).map(([id, bus], idx) => ({
      id,
      label:
        bus.label?.trim() ||
        (id === DEFAULT_OUTPUT_ID ? t.mixer.deviceFallbacks.defaultSpeaker : t.mixer.outputTitle(idx + 1)),
      deviceId: bus.deviceId ?? id,
    }));
  }, [setup.buses, t]);

  const topologyKey = useMemo(() => {
    const routeSig = setup.routes.map((r) => `${r.id}:${r.inputId}:${r.outputId}`).join('|');
    const busSig = Object.entries(setup.buses)
      .map(([id, b]) => `${id}:${b.deviceId ?? id}`)
      .sort()
      .join('|');
    return `${routeSig}||${busSig}`;
  }, [setup.routes, setup.buses]);
  const topologyKeyRef = useRef(topologyKey);
  topologyKeyRef.current = topologyKey;
  const startedTopologyRef = useRef<string | null>(null);

  const getBus = useCallback(
    (id: string): Bus => setup.buses[id] ?? { id, gainDb: 0, eq: defaultEq(), mute: false },
    [setup.buses],
  );

  const updateRoute = useCallback((routeId: string, patch: Partial<Route>) => {
    setSetup((prev) => ({
      ...prev,
      routes: prev.routes.map((r) => (r.id === routeId ? { ...r, ...patch } : r)),
    }));
  }, []);

  const updateBus = useCallback((id: string, patch: Partial<Bus>) => {
    setSetup((prev) => {
      const existing = prev.buses[id] ?? { id, gainDb: 0, eq: defaultEq(), mute: false };
      const updated = { ...existing, ...patch };
      const nextRoutes =
        patch.label !== undefined
          ? prev.routes.map((r) =>
              r.outputId === id ? { ...r, outputLabel: patch.label || id } : r,
            )
          : prev.routes;
      return {
        ...prev,
        routes: nextRoutes,
        buses: { ...prev.buses, [id]: updated },
      };
    });
    if (patch.label !== undefined) {
      setOutputEqTarget((prev) =>
        prev && prev.id === id ? { ...prev, label: patch.label || id } : prev,
      );
    }
  }, []);

  const copyRouteScope = useCallback(
    (fromRouteId: string, targetRouteId: string | 'all', scope: 'all' | 'fx' | 'eq') => {
      setSetup((prev) => {
        const source = prev.routes.find((r) => r.id === fromRouteId);
        if (!source) return prev;
        const sourceEqNode = source.fxNodes.find((n) => n.kind === 'eq');

        const routes = prev.routes.map((r) => {
          if (r.id === fromRouteId) return r;
          if (targetRouteId !== 'all' && r.id !== targetRouteId) return r;

          if (scope === 'eq') {
            if (!sourceEqNode?.eq) return r;
            const clonedEq = cloneEq(sourceEqNode.eq);
            const hasEq = r.fxNodes.some((n) => n.kind === 'eq');
            const nextNodes = hasEq
              ? r.fxNodes.map((n) =>
                  n.kind === 'eq' ? { ...n, bypass: sourceEqNode.bypass, eq: cloneEq(clonedEq) } : n,
                )
              : [...r.fxNodes, cloneFxNode(sourceEqNode)];
            return { ...r, fxNodes: nextNodes };
          }

          const nextNodes = cloneFxNodes(source.fxNodes);
          return scope === 'all'
            ? { ...r, useFx: source.useFx, gainDb: source.gainDb, fxNodes: nextNodes }
            : { ...r, useFx: source.useFx, fxNodes: nextNodes };
        });

        return { ...prev, routes };
      });
    },
    [],
  );

  const copySingleNodeTo = useCallback(
    (node: FxNode, targetRouteId: string | 'all') => {
      setSetup((prev) => ({
        ...prev,
        routes: prev.routes.map((r) => {
          if (targetRouteId === 'all') {
            // Skip modifying the node if it is already inside this route
            if (r.fxNodes.some((n) => n.id === node.id)) return r;
          } else if (r.id !== targetRouteId) {
            return r;
          }
          const existingIdx = r.fxNodes.findIndex((n) => n.kind === node.kind);
          if (existingIdx >= 0) {
            const targetId = r.fxNodes[existingIdx].id;
            const nextNodes = r.fxNodes.map((n, idx) =>
              idx === existingIdx ? cloneFxNode(node, targetId) : n,
            );
            return { ...r, fxNodes: nextNodes };
          }
          return { ...r, fxNodes: [...r.fxNodes, cloneFxNode(node)] };
        }),
      }));
    },
    [],
  );

  const handleCopyEq = useCallback((eq: EqConfig) => {
    setCopiedEq(cloneEq(eq));
  }, []);

  const handlePasteEq = useCallback(() => {
    return copiedEq ? cloneEq(copiedEq) : null;
  }, [copiedEq]);

  const openFxRack = useCallback((routeId: string, preferredKind?: FxNodeKind) => {
    const route = setupRef.current.routes.find((r) => r.id === routeId);
    if (!route) return;
    const match = preferredKind
      ? route.fxNodes.find((n) => n.kind === preferredKind)
      : route.fxNodes[0];
    setFxRackState({
      routeId,
      selectedNodeId: match?.id ?? route.fxNodes[0]?.id ?? null,
    });
  }, []);

  const openAddChannelModal = useCallback(
    (kind: 'input' | 'output') => {
      if (kind === 'input' && setupRef.current.routes.length >= 12) return;
      if (kind === 'output' && Object.keys(setupRef.current.buses).length >= 8) return;
      const busEntries = Object.entries(setupRef.current.buses);
      const firstBusId = busEntries[0]?.[0] ?? '';
      if (kind === 'input') {
        const firstIn = inputs[0]?.id ?? DEFAULT_INPUT_ID;
        setChannelModal({
          kind: 'input',
          mode: 'hardware',
          name: '',
          deviceId: firstIn,
          outputBusId: firstBusId,
        });
      } else {
        const firstOut = outputs[0]?.id ?? DEFAULT_OUTPUT_ID;
        setChannelModal({
          kind: 'output',
          mode: 'hardware',
          name: '',
          deviceId: firstOut,
          outputBusId: '',
        });
      }
    },
    [inputs, outputs],
  );

  const confirmAddChannel = useCallback(() => {
    if (!channelModal) return;
    if (channelModal.kind === 'input') {
      setSetup((prev) => {
        if (prev.routes.length >= 12) return prev;
        const targetBus = channelModal.outputBusId && prev.buses[channelModal.outputBusId]
          ? {
              id: channelModal.outputBusId,
              label: prev.buses[channelModal.outputBusId].label ?? channelModal.outputBusId,
            }
          : null;
        const base = createRoute(inputs, outputs, targetBus);
        const trimmedName = channelModal.name.trim();
        if (channelModal.mode === 'virtual') {
          const virtualIdx =
            prev.routes.filter((r) => isVirtualInputId(r.inputId)).length + 1;
          const srcBusId = getVirtualSourceBusId(channelModal.deviceId);
          const validVirtualId =
            srcBusId && prev.buses[srcBusId] ? channelModal.deviceId : VIRTUAL_INPUT_ID;
          const defaultVirtualLabel = srcBusId && prev.buses[srcBusId]
            ? `Virtual ← ${prev.buses[srcBusId].label ?? srcBusId}`
            : `Virtual Input ${virtualIdx}`;
          base.inputId = validVirtualId;
          base.inputLabel = trimmedName || defaultVirtualLabel;
        } else {
          const dev = inputs.find((d) => d.id === channelModal.deviceId) ?? inputs[0];
          base.inputId = dev?.id ?? DEFAULT_INPUT_ID;
          base.inputLabel = trimmedName || dev?.label || 'Default Microphone';
        }
        return {
          ...prev,
          routes: [...prev.routes, base],
        };
      });
    } else {
      setSetup((prev) => {
        const count = Object.keys(prev.buses).length;
        if (count >= 8) return prev;
        const newId = `bus_${Date.now().toString(36)}_${busCounter++}`;
        const trimmedName = channelModal.name.trim();
        const isVirtual = channelModal.mode === 'virtual';
        const virtualIdx =
          Object.values(prev.buses).filter((b) => b.deviceId === VIRTUAL_OUTPUT_ID).length + 1;
        const newLabel =
          trimmedName ||
          (isVirtual ? `Virtual Output ${virtualIdx}` : tRef.current.mixer.outputTitle(count + 1));
        const deviceId = isVirtual
          ? VIRTUAL_OUTPUT_ID
          : outputs.some((d) => d.id === channelModal.deviceId)
            ? channelModal.deviceId
            : outputs[0]?.id ?? DEFAULT_OUTPUT_ID;
        const newBus = createBusEntry(newId, newLabel, deviceId);
        const hadNoBuses = count === 0;
        const nextRoutes = hadNoBuses
          ? prev.routes.map((r) =>
              !r.outputId ? { ...r, outputId: newId, outputLabel: newLabel } : r,
            )
          : prev.routes;
        return {
          ...prev,
          routes: nextRoutes,
          buses: { ...prev.buses, [newId]: newBus },
        };
      });
    }
    setChannelModal(null);
  }, [channelModal, inputs, outputs]);

  const removeRoute = useCallback((routeId: string) => {
    setSetup((prev) => ({
      ...prev,
      routes: prev.routes.filter((r) => r.id !== routeId),
    }));
    setFxRackState((prev) => (prev?.routeId === routeId ? null : prev));
  }, []);

  const removeOutputBus = useCallback((busId: string) => {
    setSetup((prev) => {
      if (!prev.buses[busId]) return prev;
      const nextBuses = { ...prev.buses };
      delete nextBuses[busId];
      const remainingEntries = Object.entries(nextBuses);
      const fallbackId = remainingEntries[0]?.[0] ?? '';
      const fallbackLabel = remainingEntries[0]
        ? remainingEntries[0][1].label ?? fallbackId
        : tRef.current.mixer.unassignedOutput;
      const deletedFeedId = `${VIRTUAL_BUS_PREFIX}${busId}`;

      return {
        ...prev,
        buses: nextBuses,
        routes: prev.routes.map((r) => ({
          ...r,
          outputId: r.outputId === busId ? fallbackId : r.outputId,
          outputLabel: r.outputId === busId ? fallbackLabel : r.outputLabel,
          inputId: r.inputId === deletedFeedId ? VIRTUAL_INPUT_ID : r.inputId,
        })),
      };
    });
    setOutputEqTarget((prev) => (prev?.id === busId ? null : prev));
  }, []);

  const startEngine = useCallback(async () => {
    if (engineRef.current) return;
    setStartupCountdown(null);
    setStatus(emptyStatus());

    const engine = new AudioEngine(setupRef, (nextStatus) => {
      setStatus(nextStatus);
    });
    const ctrl = sessionControlsRef.current;
    engine.setSessionControls(ctrl.masterVol, ctrl.masterMute, ctrl.micVol, ctrl.micMute);
    engineRef.current = engine;

    try {
      await engine.start();
      startedTopologyRef.current = topologyKeyRef.current;
      setRunning(true);
      const devs = await listAudioDevices();
      setInputs(devs.inputs);
      setOutputs(devs.outputs);
    } catch (err) {
      startedTopologyRef.current = null;
      engineRef.current = null;
      setRunning(false);
      setStatus({
        ...emptyStatus(),
        error: err instanceof Error ? err.message : 'Unknown audio engine error.',
      });
    }
  }, []);

  const stopEngine = useCallback(() => {
    setStartupCountdown(null);
    startedTopologyRef.current = null;
    engineRef.current?.stop();
    engineRef.current = null;
    setRunning(false);
    setStatus(emptyStatus());
  }, []);

  const toggleEngine = useCallback(async () => {
    if (running) {
      stopEngine();
      return;
    }
    await startEngine();
  }, [running, startEngine, stopEngine]);

  // Automatically rebuild the Web Audio graph when inputs/outputs are added, deleted, or re-routed while live
  useEffect(() => {
    if (!running || startedTopologyRef.current === null) return;
    if (startedTopologyRef.current === topologyKey) return;
    const timer = window.setTimeout(() => {
      if (!engineRef.current) return;
      engineRef.current.stop();
      engineRef.current = null;
      void startEngine();
    }, 150);
    return () => window.clearTimeout(timer);
  }, [running, topologyKey, startEngine]);

  // Automatic startup and startup delay countdown on initial mount
  useEffect(() => {
    const initial = loadAppSettings();
    if (!initial.autoStartEngine) return;

    if (initial.startupDelaySec <= 0) {
      void startEngine();
      return;
    }

    let remaining = initial.startupDelaySec;
    setStartupCountdown(remaining);
    const interval = window.setInterval(() => {
      remaining -= 1;
      if (remaining <= 0) {
        window.clearInterval(interval);
        setStartupCountdown(null);
        void startEngine();
      } else {
        setStartupCountdown(remaining);
      }
    }, 1000);

    return () => window.clearInterval(interval);
  }, [startEngine]);

  const runUpdateCheck = useCallback(
    async (channelOverride?: AppSettings['updateChannel']) => {
      setCheckingUpdates(true);
      setUpdateStatusMessage(null);
      const res = await performUpdateCheck(channelOverride ?? appSettings.updateChannel, tRef.current);
      setAppSettings((prev) => ({
        ...prev,
        lastUpdateCheckAt: res.checkedAt,
        lastUpdateVersion: res.latestVersion,
        lastUpdateNotes: res.notes,
        lastUpdateUrl: res.url,
      }));
      setUpdateStatusMessage(res.statusNote);
      setCheckingUpdates(false);
    },
    [appSettings.updateChannel],
  );

  // Automatic scheduled update check on initial mount
  useEffect(() => {
    const initial = loadAppSettings();
    if (!shouldRunScheduledUpdateCheck(initial)) return;
    void runUpdateCheck(initial.updateChannel);
    // Only evaluate automatic schedule once on app startup
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const updateAppSetting = useCallback(
    <K extends keyof AppSettings>(key: K, value: AppSettings[K], markCustomIfLayout = false) => {
      setAppSettings((prev) => ({
        ...prev,
        [key]: value,
        uiPreset: markCustomIfLayout ? 'custom' : prev.uiPreset,
      }));
    },
    [],
  );

  const updateThemeCustom = useCallback((updater: (prev: ThemeSettings) => ThemeSettings) => {
    setTheme((prev) => updater(prev));
    setAppSettings((prev) => (prev.uiPreset === 'custom' ? prev : { ...prev, uiPreset: 'custom' }));
  }, []);

  const applyUiPreset = useCallback((preset: UiPresetDef) => {
    setTheme({ ...preset.theme });
    setAppSettings((prev) => ({
      ...prev,
      uiPreset: preset.id,
      ...preset.layout,
    }));
  }, []);

  useEffect(() => {
    if (!isDesktop) return;
    let mounted = true;
    const syncMax = () => {
      void desktopIsMaximized().then((max) => {
        if (mounted && typeof max === 'boolean') setWindowMaximized(max);
      });
    };
    syncMax();
    window.addEventListener('resize', syncMax);
    return () => {
      mounted = false;
      window.removeEventListener('resize', syncMax);
    };
  }, [isDesktop]);

  // Replace default browser/WebView2 context menu and browser shortcuts with native desktop GUI behavior
  useEffect(() => {
    const handleContextMenu = (e: MouseEvent) => {
      const target = e.target as HTMLElement | null;
      if (target?.closest('input, textarea, [contenteditable="true"]')) {
        setContextMenu(null);
        return;
      }
      e.preventDefault();
      const zoom = appSettings.uiZoom || 1;
      const menuW = 216;
      const menuH = isDesktop ? 320 : 256;
      const maxX = Math.max(8, window.innerWidth / zoom - menuW - 8);
      const maxY = Math.max(8, window.innerHeight / zoom - menuH - 8);
      setContextMenu({
        x: Math.min(Math.max(8, e.clientX / zoom), maxX),
        y: Math.min(Math.max(8, e.clientY / zoom), maxY),
      });
    };

    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        setContextMenu(null);
        setChannelModal(null);
        return;
      }
      const key = e.key.toLowerCase();
      const mod = e.ctrlKey || e.metaKey;
      const isBrowserRefresh = e.key === 'F5' || (mod && key === 'r');
      const isBrowserChrome =
        (mod && (key === 'p' || key === 's' || key === 'u')) ||
        (e.altKey && (e.key === 'ArrowLeft' || e.key === 'ArrowRight'));
      const isDesktopDevTools =
        isDesktop && (e.key === 'F12' || (mod && e.shiftKey && (key === 'i' || key === 'j' || key === 'c')));

      if (isBrowserChrome || (isDesktop && (isBrowserRefresh || isDesktopDevTools))) {
        e.preventDefault();
      }
    };

    const handleDismiss = () => setContextMenu(null);
    const handleDragStart = (e: DragEvent) => {
      const target = e.target as HTMLElement | null;
      if (!target?.closest('[draggable="true"], input, textarea')) {
        e.preventDefault();
      }
    };

    window.addEventListener('contextmenu', handleContextMenu);
    window.addEventListener('keydown', handleKeyDown);
    window.addEventListener('mousedown', handleDismiss);
    window.addEventListener('resize', handleDismiss);
    window.addEventListener('blur', handleDismiss);
    window.addEventListener('dragstart', handleDragStart);
    return () => {
      window.removeEventListener('contextmenu', handleContextMenu);
      window.removeEventListener('keydown', handleKeyDown);
      window.removeEventListener('mousedown', handleDismiss);
      window.removeEventListener('resize', handleDismiss);
      window.removeEventListener('blur', handleDismiss);
      window.removeEventListener('dragstart', handleDragStart);
    };
  }, [appSettings.uiZoom, isDesktop]);

  const handleCornerClose = useCallback(() => {
    setShowThemeMenu(false);
    setOpenCopyRouteId(null);
    if (isDesktop) {
      if (appSettings.minimizeToTrayOnClose) {
        desktopHideToTray();
      } else {
        stopEngine();
        desktopHideToTray();
      }
      return;
    }
    if (appSettings.minimizeToTrayOnClose) {
      setMinimizedToTray(true);
    } else {
      stopEngine();
      setFxRackState(null);
      setOutputEqTarget(null);
    }
  }, [appSettings.minimizeToTrayOnClose, isDesktop, stopEngine]);

  const handleTitlebarMouseDown = useCallback(
    (e: React.MouseEvent<HTMLDivElement>) => {
      if (!isDesktop || e.button !== 0) return;
      const target = e.target as HTMLElement | null;
      if (target?.closest('button, input, select, a, .theme-popover, .latency-popover')) return;
      desktopStartDragging();
    },
    [isDesktop],
  );

  const handleToggleMaximize = useCallback(() => {
    if (!isDesktop) return;
    void desktopToggleMaximize().then((max) => {
      if (typeof max === 'boolean') setWindowMaximized(max);
    });
  }, [isDesktop]);

  const executeHotkeyAction = useCallback(
    (actionId: HotkeyActionId) => {
      switch (actionId) {
        case 'toggleEngine':
          void toggleEngine();
          break;
        case 'toggleMasterMute':
          setMasterMute((m) => !m);
          break;
        case 'masterVolUp':
          setMasterMute(false);
          setMasterVol((v) => Math.min(1, Math.round((v + 0.05) * 100) / 100));
          break;
        case 'masterVolDown':
          setMasterVol((v) => Math.max(0, Math.round((v - 0.05) * 100) / 100));
          break;
        case 'toggleMicMute': {
          const firstRoute = setupRef.current.routes[0];
          if (firstRoute) {
            updateRoute(firstRoute.id, { mute: !firstRoute.mute });
          }
          setMicMute((m) => !m);
          break;
        }
        case 'toggleInput1Fx': {
          const firstRoute = setupRef.current.routes[0];
          if (firstRoute) {
            updateRoute(firstRoute.id, { useFx: !firstRoute.useFx });
          }
          break;
        }
        case 'toggleTray':
          setMinimizedToTray((t) => !t);
          break;
      }
    },
    [toggleEngine, updateRoute],
  );

  // Global keyboard & media-key hotkey listener + hotkey capture mode
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (recordingHotkeyAction) {
        if (e.key === 'Escape') {
          e.preventDefault();
          e.stopPropagation();
          setRecordingHotkeyAction(null);
          return;
        }
        const captured = formatHotkeyFromEvent(e);
        if (!captured) return;
        e.preventDefault();
        e.stopPropagation();
        setAppSettings((prev) => ({
          ...prev,
          hotkeys: { ...prev.hotkeys, [recordingHotkeyAction]: captured },
        }));
        setLastTriggeredHotkey(tRef.current.settings.hotkeysCard.boundFeedback(formatBindingDisplay(captured)));
        setRecordingHotkeyAction(null);
        return;
      }

      if (!appSettings.hotkeysEnabled) return;

      const target = e.target as HTMLElement | null;
      const isTextField =
        target &&
        (target.tagName === 'INPUT' ||
          target.tagName === 'TEXTAREA' ||
          target.tagName === 'SELECT' ||
          target.isContentEditable);

      for (const action of HOTKEY_ACTIONS) {
        const binding = appSettings.hotkeys[action.id];
        if (!binding) continue;
        if (
          isTextField &&
          !isMediaKeyBinding(binding) &&
          !e.ctrlKey &&
          !e.altKey &&
          !e.metaKey &&
          !/^F\d{1,2}$/i.test(e.key)
        ) {
          continue;
        }
        if (matchesHotkey(e, binding)) {
          e.preventDefault();
          executeHotkeyAction(action.id);
          const actionTitle = tRef.current.settings.hotkeysCard.actions[action.id]?.label ?? action.label;
          setLastTriggeredHotkey(`${actionTitle} (${formatBindingDisplay(binding)})`);
          break;
        }
      }
    };

    window.addEventListener('keydown', onKeyDown, true);
    return () => window.removeEventListener('keydown', onKeyDown, true);
  }, [recordingHotkeyAction, appSettings.hotkeysEnabled, appSettings.hotkeys, executeHotkeyAction]);

  // Hardware Media Session API integration for OS-level media transport keys
  useEffect(() => {
    if (!('mediaSession' in navigator) || !navigator.mediaSession) return;
    const ms = navigator.mediaSession;
    const enabled = appSettings.hotkeysEnabled && appSettings.mediaSessionEnabled;

    const safeSet = (action: MediaSessionAction, handler: MediaSessionActionHandler | null) => {
      try {
        ms.setActionHandler(action, handler);
      } catch {
        // Ignore unsupported media session actions in specific browsers
      }
    };

    if (!enabled) {
      safeSet('play', null);
      safeSet('pause', null);
      safeSet('stop', null);
      return;
    }

    ms.playbackState = running ? 'playing' : 'paused';
    safeSet('play', () => {
      void startEngine();
      setLastTriggeredHotkey(tRef.current.settings.hotkeysCard.mediaPlayLabel);
    });
    safeSet('pause', () => {
      setMasterMute((m) => !m);
      setLastTriggeredHotkey(tRef.current.settings.hotkeysCard.mediaPauseLabel);
    });
    safeSet('stop', () => {
      stopEngine();
      setLastTriggeredHotkey(tRef.current.settings.hotkeysCard.mediaStopLabel);
    });

    return () => {
      safeSet('play', null);
      safeSet('pause', null);
      safeSet('stop', null);
    };
  }, [
    appSettings.hotkeysEnabled,
    appSettings.mediaSessionEnabled,
    running,
    startEngine,
    stopEngine,
  ]);

  const effViewportH = viewportH / clampUiZoom(appSettings.uiZoom);
  // Reserve full space for custom titlebar, nav row, optional telemetry bar, toolbar, strip chrome & bottom buttons
  const chromeOverhead = (appSettings.showTelemetryBar ? 412 : 332) + (isDesktop ? 6 : 0);
  const stripHeight = Math.min(440, Math.max(150, Math.round(effViewportH - chromeOverhead)));
  const winStripHeight = Math.min(460, Math.max(150, Math.round(effViewportH - (appSettings.showTelemetryBar ? 330 : 250))));

  const activeMasterPeak = useMemo(
    () => Object.values(status.outputs).reduce((m, v) => Math.max(m, v), 0),
    [status.outputs],
  );
  const activeMicPeak = useMemo(
    () => Object.values(status.inputs).reduce((m, v) => Math.max(m, v), 0),
    [status.inputs],
  );
  const { activeFxCount, totalFxSlots, maxChainDspMs } = useMemo(() => {
    let active = 0;
    let total = 0;
    let maxDsp = 0;
    for (const r of setup.routes) {
      total += r.fxNodes.length;
      if (r.useFx) {
        for (const n of r.fxNodes) {
          if (!n.bypass) active++;
        }
      }
      maxDsp = Math.max(maxDsp, computeChainDspLatencyMs(r.fxNodes, r.useFx));
    }
    return { activeFxCount: active, totalFxSlots: total, maxChainDspMs: maxDsp };
  }, [setup.routes]);

  const totalEstLatencyMs =
    maxChainDspMs + status.blockLatencyMs + status.baseLatencyMs + status.outputLatencyMs;

  const activeRackIndex = fxRackState
    ? setup.routes.findIndex((r) => r.id === fxRackState.routeId)
    : -1;
  const activeRackRoute = activeRackIndex >= 0 ? setup.routes[activeRackIndex] : null;

  return (
    <I18nProvider lang={appSettings.language}>
      <div
        className={`app-root${minimizedToTray ? ' tray-hidden' : ''}${isDesktop ? ' desktop-frameless' : ''}${windowMaximized ? ' desktop-maximized' : ''}`}
      >
        {/* Custom frameless window title bar with drag region and native SVG window controls */}
        <div
          className="custom-titlebar"
          onMouseDown={handleTitlebarMouseDown}
          onDoubleClick={(e) => {
            if (!(e.target as HTMLElement | null)?.closest('button')) {
              handleToggleMaximize();
            }
          }}
        >
          <div className="titlebar-brand">
            <span className="titlebar-logo" aria-hidden="true">
              <svg width="11" height="11" viewBox="0 0 16 16" fill="none">
                <rect x="2" y="2" width="2.2" height="12" rx="1.1" fill="currentColor" opacity="0.45" />
                <rect x="1.1" y="4.8" width="4" height="2.4" rx="1.1" fill="currentColor" />
                <rect x="6.9" y="2" width="2.2" height="12" rx="1.1" fill="currentColor" opacity="0.45" />
                <rect x="6" y="9" width="4" height="2.4" rx="1.1" fill="currentColor" />
                <rect x="11.8" y="2" width="2.2" height="12" rx="1.1" fill="currentColor" opacity="0.45" />
                <rect x="10.9" y="6.2" width="4" height="2.4" rx="1.1" fill="currentColor" />
              </svg>
            </span>
            <span className="titlebar-name">Windows Audio Mixer</span>
            {isDesktop && <span className="titlebar-engine-badge">NATIVE</span>}
          </div>

          <div className="titlebar-drag-spacer" />

          <div className="titlebar-win-controls">
            {isDesktop && (
              <>
                <button
                  type="button"
                  className="win-ctrl-btn"
                  title="Minimize"
                  aria-label="Minimize"
                  onClick={desktopMinimize}
                >
                  <svg width="11" height="11" viewBox="0 0 12 12" fill="none">
                    <path d="M2 6h8" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" />
                  </svg>
                </button>
                <button
                  type="button"
                  className="win-ctrl-btn"
                  title={windowMaximized ? 'Restore' : 'Maximize'}
                  aria-label={windowMaximized ? 'Restore' : 'Maximize'}
                  onClick={handleToggleMaximize}
                >
                  {windowMaximized ? (
                    <svg width="10" height="10" viewBox="0 0 12 12" fill="none">
                      <rect x="1.5" y="3.5" width="7" height="7" rx="1" stroke="currentColor" strokeWidth="1.25" />
                      <path d="M3.5 3.5V2.2a1 1 0 0 1 1-1H9.8a1 1 0 0 1 1 1v5.3a1 1 0 0 1-1 1H8.5" stroke="currentColor" strokeWidth="1.25" />
                    </svg>
                  ) : (
                    <svg width="10" height="10" viewBox="0 0 12 12" fill="none">
                      <rect x="1.8" y="1.8" width="8.4" height="8.4" rx="1.2" stroke="currentColor" strokeWidth="1.25" />
                    </svg>
                  )}
                </button>
              </>
            )}
            <button
              type="button"
              className="win-ctrl-btn close"
              title={
                appSettings.minimizeToTrayOnClose
                  ? t.cornerClose.minimizeTip
                  : t.cornerClose.stopTip
              }
              aria-label={t.cornerClose.minimizeTip}
              onClick={handleCornerClose}
            >
              <svg width="10" height="10" viewBox="0 0 12 12" fill="none">
                <path d="M2.5 2.5l7 7M9.5 2.5l-7 7" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" />
              </svg>
            </button>
          </div>
        </div>

        {/* Navigation tabs, live latency status bar & adaptive theme popover */}
        <div className="app-nav-row">
          <div className="row">
            <button
              type="button"
              className={`tab-btn${activeTab === 'mixer' ? ' active' : ''}`}
              onClick={() => setActiveTab('mixer')}
            >
              {t.tabs.mixer}
            </button>
            <button
              type="button"
              className={`tab-btn${activeTab === 'windows' ? ' active' : ''}`}
              onClick={() => setActiveTab('windows')}
            >
              {t.tabs.windows}
            </button>
            <button
              type="button"
              className={`tab-btn${activeTab === 'settings' ? ' active' : ''}`}
              onClick={() => setActiveTab('settings')}
            >
              {t.tabs.settings}
            </button>
          </div>

          <div className="row" style={{ gap: 10 }}>
            <LatencyStatusBar
              running={running}
              startingCountdown={startupCountdown}
              status={status}
              routes={setup.routes}
              usedBuses={usedBuses}
              onToggleEngine={() => void toggleEngine()}
            />

            <div className="theme-control-wrap" ref={themeWrapRef}>
              <button
                type="button"
                className={`btn${showThemeMenu ? ' active' : ''}`}
                onClick={() => setShowThemeMenu((v) => !v)}
                title={t.theme.buttonTitle}
              >
                {t.theme.button}
              </button>

              {showThemeMenu && (
                <div className="theme-popover">
                  <span className="theme-section-label">{t.theme.backgroundMode}</span>
                  <div className="theme-mode-row">
                    {(['auto', 'dark', 'light'] as ThemeMode[]).map((m) => (
                      <button
                        key={m}
                        type="button"
                        className={`studio-pill-btn${theme.mode === m ? ' active' : ''}`}
                        onClick={() => updateThemeCustom((prev) => ({ ...prev, mode: m }))}
                      >
                        {t.theme.modes[m]}
                      </button>
                    ))}
                  </div>

                  <span className="theme-section-label">{t.theme.adoptTint}</span>
                  <div className="theme-swatches-row">
                    {THEME_PRESETS.map((p) => {
                      const isActive =
                        Boolean(p.neutral) === theme.neutral &&
                        (p.neutral || theme.tintHex.toLowerCase() === p.hex.toLowerCase());
                      return (
                        <button
                          key={p.id}
                          type="button"
                          className={`theme-swatch-btn${isActive ? ' active' : ''}`}
                          style={{ background: p.hex }}
                          title={t.theme.presets[p.id] ?? p.label}
                          onClick={() =>
                            updateThemeCustom((prev) => ({
                              ...prev,
                              tintHex: p.hex,
                              neutral: Boolean(p.neutral),
                            }))
                          }
                        />
                      );
                    })}
                    <input
                      type="color"
                      className="theme-color-picker"
                      value={theme.tintHex}
                      title={t.theme.customTintTitle}
                      onChange={(e) =>
                        updateThemeCustom((prev) => ({
                          ...prev,
                          tintHex: e.target.value,
                          neutral: false,
                        }))
                      }
                    />
                  </div>

                  <div className="fx-setting-item">
                    <div className="fx-setting-head">
                      <span className="theme-section-label">{t.theme.glassOpacity}</span>
                      <span className="mono-sm">{Math.round(theme.glassOpacity * 100)}%</span>
                    </div>
                    <RangeSlider
                      className="studio-h-slider"
                      min={0.22}
                      max={0.85}
                      step={0.02}
                      value={theme.glassOpacity}
                      resetValue={DEFAULT_THEME.glassOpacity}
                      onValueChange={(v) => updateThemeCustom((prev) => ({ ...prev, glassOpacity: v }))}
                    />
                  </div>

                  <div className="fx-setting-item">
                    <div className="fx-setting-head">
                      <span className="theme-section-label">{t.theme.backdropBlur}</span>
                      <span className="mono-sm">{theme.glassBlur} px</span>
                    </div>
                    <RangeSlider
                      className="studio-h-slider"
                      min={6}
                      max={34}
                      step={1}
                      value={theme.glassBlur}
                      resetValue={DEFAULT_THEME.glassBlur}
                      onValueChange={(v) =>
                        updateThemeCustom((prev) => ({ ...prev, glassBlur: Math.round(v) }))
                      }
                    />
                  </div>

                  <button
                    type="button"
                    className="studio-pill-btn"
                    onClick={() => updateThemeCustom(() => DEFAULT_THEME)}
                  >
                    {t.theme.resetTheme}
                  </button>
                </div>
              )}
            </div>
          </div>
        </div>

        {/* Automatic startup countdown banner */}
        {startupCountdown !== null && (
          <div className="startup-banner">
            <span className="status-dot amber" />
            <span>
              {t.startup.autoStartingIn} <strong className="mono">{startupCountdown}s</strong>...
            </span>
            <div className="row" style={{ marginLeft: 'auto', gap: 6 }}>
              <button type="button" className="btn primary" onClick={() => void startEngine()}>
                {t.startup.startNow}
              </button>
              <button type="button" className="btn" onClick={() => setStartupCountdown(null)}>
                {t.startup.cancel}
              </button>
            </div>
          </div>
        )}

        {/* Main window live telemetry strip */}
        {appSettings.showTelemetryBar && (
          <div className="info-cards-bar">
            <div className={`info-card${running ? ' reactive' : ''}`}>
              <span className="info-label">{t.telemetry.audioEngine}</span>
              <span className="info-value">
                <span className={`status-dot${running ? ' accent' : ''}`} />
                {running ? t.telemetry.running : t.telemetry.stopped}
              </span>
            </div>
            <div className="info-card">
              <span className="info-label">{t.telemetry.sampleRateBlock}</span>
              <span className="info-value mono">
                {(status.sampleRate / 1000).toFixed(1)} kHz · {status.blockSize} {t.telemetry.smp}
              </span>
            </div>
            <div className="info-card">
              <span className="info-label">{t.telemetry.activeIoFx}</span>
              <span className="info-value mono">
                {setup.routes.length} {t.telemetry.inUnit} · {usedBuses.length} {t.telemetry.outUnit} · {activeFxCount}/{totalFxSlots} {t.telemetry.fxUnit}
              </span>
            </div>
            <div className="info-card">
              <span className="info-label">{t.telemetry.fxDspDelay}</span>
              <span className="info-value mono-accent">+{maxChainDspMs.toFixed(1)} ms</span>
            </div>
            <div className="info-card">
              <span className="info-label">{t.telemetry.estTotalLatency}</span>
              <span className="info-value mono">
                {totalEstLatencyMs.toFixed(1)} ms
                <span className="info-sub"> ({status.blockLatencyMs.toFixed(1)}ms {t.telemetry.blkUnit})</span>
              </span>
            </div>
            <div className={`info-card${activeMasterPeak > 0.05 ? ' reactive' : ''}`}>
              <span className="info-label">{t.telemetry.masterPeak}</span>
              <span className="info-value mono">
                {activeMasterPeak > 0.0001 ? `${toDb(activeMasterPeak).toFixed(1)} dB` : '-∞ dB'}
              </span>
            </div>
          </div>
        )}

        {activeTab === 'mixer' && (
          <>
            {/* Mixer toolbar */}
            <div className="row-wrap">
              <button
                type="button"
                className={`btn${running ? ' active-danger' : ' primary'}`}
                onClick={() => void toggleEngine()}
              >
                {running ? t.mixer.stop : t.mixer.start}
              </button>
              <button
                type="button"
                className="btn"
                disabled={setup.routes.length >= 12}
                onClick={() => openAddChannelModal('input')}
                title={t.mixer.addInputTip}
              >
                {t.mixer.addInput}
              </button>
              <button
                type="button"
                className="btn"
                disabled={usedBuses.length >= 8}
                onClick={() => openAddChannelModal('output')}
                title={t.mixer.addOutputTip}
              >
                {t.mixer.addOutput}
              </button>
              <span className="weak">{t.mixer.feedbackWarning}</span>
              <span className="weak-mono" style={{ marginLeft: 'auto' }}>
                {appSettings.showSignalPath ? `${t.mixer.signalPath} · ` : ''}
                {t.mixer.sliderHint}
              </span>
            </div>

            {status.error && <div className="error-label">{status.error}</div>}

            {/* Horizontal mixer strips */}
            <div className="mixer-scroll">
              <div className="mixer-row">
                {setup.routes.length === 0 ? (
                  <div className="empty-strip-placeholder">
                    <span className="strong">{t.mixer.noInputsTitle}</span>
                    <span className="weak">{t.mixer.noInputsDesc}</span>
                    <button
                      type="button"
                      className="btn primary"
                      onClick={() => openAddChannelModal('input')}
                    >
                      {t.mixer.addInput}
                    </button>
                  </div>
                ) : (
                  setup.routes.map((route, i) => {
                    const enabledCount = route.useFx
                      ? route.fxNodes.filter((n) => !n.bypass).length
                      : 0;
                    const chainDspMs = computeChainDspLatencyMs(route.fxNodes, route.useFx);
                    const peak = status.inputs[route.id] ?? 0;
                    const isLive = running && peak > 0.01 && !route.mute;
                    const otherRoutes = setup.routes
                      .map((r, idx) => ({
                        id: r.id,
                        idx,
                        label: `${t.mixer.inShort(idx + 1)}: ${translateDeviceLabel(r.inputLabel, t)}`,
                      }))
                      .filter((o) => o.id !== route.id);
                    const isCopyOpen = openCopyRouteId === route.id;

                    return (
                      <div
                        key={route.id}
                        className={`group-box strip-card${appSettings.compactStrips ? ' compact' : ''}${isLive ? ' signal-live' : ''}${route.mute ? ' muted-strip' : ''}`}
                      >
                      <div className="strip-card-head">
                        <span className="strong strip-card-title">
                          {t.mixer.inputTitle(i + 1)}
                        </span>
                        {isVirtualInputId(route.inputId) && (
                          <span className="strip-virtual-badge">Virtual</span>
                        )}
                        <div className="strip-head-actions">
                          <div className="copy-menu-wrap" data-strip-copy-wrap>
                            <button
                              type="button"
                              className={`strip-copy-btn${isCopyOpen ? ' active' : ''}`}
                              title={t.mixer.copyBtnTip}
                              onClick={() => setOpenCopyRouteId(isCopyOpen ? null : route.id)}
                            >
                              {t.mixer.copyBtn}
                            </button>

                            {isCopyOpen && (
                              <div className="copy-popover strip-anchored">
                                <div className="copy-section-label">{t.mixer.clipboardInput(i + 1)}</div>
                                <button
                                  type="button"
                                  className="copy-menu-item"
                                  onClick={() => {
                                    setCopiedRouteChain({
                                      fxNodes: cloneFxNodes(route.fxNodes),
                                      useFx: route.useFx,
                                      gainDb: route.gainDb,
                                    });
                                    const eqNode = route.fxNodes.find((n) => n.kind === 'eq');
                                    if (eqNode?.eq) handleCopyEq(eqNode.eq);
                                    setOpenCopyRouteId(null);
                                  }}
                                >
                                  {t.mixer.copyAllChain}
                                </button>
                                {copiedRouteChain && (
                                  <button
                                    type="button"
                                    className="copy-menu-item accent"
                                    onClick={() => {
                                      updateRoute(route.id, {
                                        fxNodes: cloneFxNodes(copiedRouteChain.fxNodes),
                                        useFx: copiedRouteChain.useFx,
                                        gainDb: copiedRouteChain.gainDb,
                                      });
                                      setOpenCopyRouteId(null);
                                    }}
                                  >
                                    {t.mixer.pasteAllChain}
                                  </button>
                                )}
                                {copiedEq && (
                                  <button
                                    type="button"
                                    className="copy-menu-item accent"
                                    onClick={() => {
                                      const hasEq = route.fxNodes.some((n) => n.kind === 'eq');
                                      const nextNodes = hasEq
                                        ? route.fxNodes.map((n) =>
                                            n.kind === 'eq' ? { ...n, eq: cloneEq(copiedEq) } : n,
                                          )
                                        : route.fxNodes;
                                      updateRoute(route.id, { fxNodes: nextNodes });
                                      setOpenCopyRouteId(null);
                                    }}
                                  >
                                    {t.mixer.pasteEqOnly}
                                  </button>
                                )}

                                {otherRoutes.length > 0 && (
                                  <>
                                    <div className="sep-h" />
                                    <div className="copy-section-label">{t.mixer.copyFromSource}</div>
                                    {otherRoutes.map((o) => (
                                      <div key={`cf_${o.id}`} className="copy-source-row">
                                        <span className="copy-source-name truncate" title={o.label}>
                                          {t.mixer.inShort(o.idx + 1)}
                                        </span>
                                        <button
                                          type="button"
                                          className="copy-mini-btn"
                                          title={o.label}
                                          onClick={() => {
                                            copyRouteScope(o.id, route.id, 'all');
                                            setOpenCopyRouteId(null);
                                          }}
                                        >
                                          {t.mixer.allShort}
                                        </button>
                                        <button
                                          type="button"
                                          className="copy-mini-btn"
                                          title={o.label}
                                          onClick={() => {
                                            copyRouteScope(o.id, route.id, 'fx');
                                            setOpenCopyRouteId(null);
                                          }}
                                        >
                                          {t.mixer.fxShort}
                                        </button>
                                        <button
                                          type="button"
                                          className="copy-mini-btn"
                                          title={o.label}
                                          onClick={() => {
                                            copyRouteScope(o.id, route.id, 'eq');
                                            setOpenCopyRouteId(null);
                                          }}
                                        >
                                          {t.mixer.eqShort}
                                        </button>
                                      </div>
                                    ))}

                                    <div className="sep-h" />
                                    <div className="copy-section-label">{t.mixer.applyToOthers}</div>
                                    <div className="row" style={{ gap: 4 }}>
                                      <button
                                        type="button"
                                        className="copy-mini-btn flex-1"
                                        onClick={() => {
                                          copyRouteScope(route.id, 'all', 'all');
                                          setOpenCopyRouteId(null);
                                        }}
                                      >
                                        {t.mixer.allFxGain}
                                      </button>
                                      <button
                                        type="button"
                                        className="copy-mini-btn flex-1"
                                        onClick={() => {
                                          copyRouteScope(route.id, 'all', 'eq');
                                          setOpenCopyRouteId(null);
                                        }}
                                      >
                                        {t.mixer.eqOnly}
                                      </button>
                                    </div>
                                  </>
                                )}
                              </div>
                            )}
                          </div>
                          <span className="strip-fx-badge">
                            {enabledCount}/{route.fxNodes.length} {t.mixer.fxShort}
                          </span>
                          <button
                            type="button"
                            className="win-icon-btn small close"
                            title={t.mixer.deleteInputTip}
                            aria-label={t.mixer.deleteInputTip}
                            onClick={() => removeRoute(route.id)}
                          >
                            ×
                          </button>
                        </div>
                      </div>

                      {isVirtualInputId(route.inputId) && (
                        <input
                          type="text"
                          className="bus-name-input"
                          value={route.inputLabel}
                          placeholder={`Virtual Input ${i + 1}`}
                          title="Rename virtual input channel"
                          onChange={(e) => updateRoute(route.id, { inputLabel: e.target.value })}
                        />
                      )}

                      <select
                        className="select"
                        value={route.inputId}
                        onChange={(e) => {
                          const nextId = e.target.value;
                          if (nextId === VIRTUAL_INPUT_ID) {
                            updateRoute(route.id, {
                              inputId: nextId,
                              inputLabel: isVirtualInputId(route.inputId)
                                ? route.inputLabel
                                : `Virtual Input ${i + 1}`,
                            });
                            return;
                          }
                          const srcBusId = getVirtualSourceBusId(nextId);
                          if (srcBusId) {
                            const bus = usedBuses.find((b) => b.id === srcBusId);
                            updateRoute(route.id, {
                              inputId: nextId,
                              inputLabel: `Virtual ← ${bus?.label ?? srcBusId}`,
                            });
                            return;
                          }
                          const dev = inputs.find((d) => d.id === nextId);
                          updateRoute(route.id, {
                            inputId: nextId,
                            inputLabel: dev?.label ?? nextId,
                          });
                        }}
                      >
                        <optgroup label="Hardware Devices">
                          {inputs.map((dev) => (
                            <option key={dev.id} value={dev.id}>
                              {translateDeviceLabel(dev.label, t)}
                            </option>
                          ))}
                        </optgroup>
                        <optgroup label="Virtual Channels">
                          <option value={VIRTUAL_INPUT_ID}>Silent Virtual Input</option>
                          {usedBuses
                            .filter((b) => b.id !== route.outputId)
                            .map((bus) => (
                              <option key={`${VIRTUAL_BUS_PREFIX}${bus.id}`} value={`${VIRTUAL_BUS_PREFIX}${bus.id}`}>
                                Virtual ← {translateDeviceLabel(bus.label, t)}
                              </option>
                            ))}
                        </optgroup>
                      </select>
                      <select
                        className="select"
                        value={usedBuses.some((b) => b.id === route.outputId) ? route.outputId : ''}
                        onChange={(e) => {
                          const target = usedBuses.find((b) => b.id === e.target.value);
                          updateRoute(route.id, {
                            outputId: e.target.value,
                            outputLabel: target?.label ?? t.mixer.unassignedOutput,
                          });
                        }}
                      >
                        {(usedBuses.length === 0 || !usedBuses.some((b) => b.id === route.outputId)) && (
                          <option value="">{t.mixer.unassignedOutput}</option>
                        )}
                        {usedBuses.map((bus) => (
                          <option key={bus.id} value={bus.id}>
                            {translateDeviceLabel(bus.label, t)}
                          </option>
                        ))}
                      </select>

                      <div className="strip-meter-meta">
                        <DbStrip
                          peak={peak}
                          faderDb={route.gainDb}
                          onChangeFader={(db) => updateRoute(route.id, { gainDb: db })}
                          height={stripHeight}
                          showPeakHold={appSettings.showPeakHold}
                        />
                        <div className="strip-side-info">
                          <div className="side-stat">
                            <span className="info-label">{t.mixer.peak}</span>
                            <span className="mono-sm">
                              {peak > 0.0001 ? `${toDb(peak).toFixed(1)}` : '-∞'}
                            </span>
                          </div>
                          <div className="side-stat">
                            <span className="info-label">{t.mixer.dsp}</span>
                            <span className="mono-accent-sm">{chainDspMs.toFixed(1)}ms</span>
                          </div>
                          <div className="side-stat">
                            <span className="info-label">{t.mixer.chain}</span>
                            <span className="mono-sm">{route.useFx ? t.mixer.on : t.mixer.byp}</span>
                          </div>
                        </div>
                      </div>

                      <span className="mono">
                        {route.gainDb >= 0 ? `+${route.gainDb.toFixed(1)}` : route.gainDb.toFixed(1)}{' '}
                        dB
                      </span>

                      <div className="strip-controls">
                        <button
                          type="button"
                          className={`btn${route.mute ? ' mute-active' : ''}`}
                          aria-pressed={route.mute}
                          onClick={() => updateRoute(route.id, { mute: !route.mute })}
                        >
                          {t.mixer.muteShort}
                        </button>
                        <button
                          type="button"
                          className={`btn${route.useFx ? ' active' : ''}`}
                          onClick={() => updateRoute(route.id, { useFx: !route.useFx })}
                        >
                          {t.mixer.fxShort}
                        </button>
                        <button type="button" className="btn" onClick={() => openFxRack(route.id, 'eq')}>
                          {t.mixer.eqShort}
                        </button>
                        <button
                          type="button"
                          className="btn flex-grow"
                          onClick={() => openFxRack(route.id)}
                        >
                          {t.mixer.fxRack}
                        </button>
                      </div>
                    </div>
                  );
                  })
                )}

              <div className="sep-v" />

              {usedBuses.length === 0 ? (
                <div className="empty-strip-placeholder">
                  <span className="strong">{t.mixer.noOutputsTitle}</span>
                  <span className="weak">{t.mixer.noOutputsDesc}</span>
                  <button
                    type="button"
                    className="btn primary"
                    onClick={() => openAddChannelModal('output')}
                  >
                    {t.mixer.addOutput}
                  </button>
                </div>
              ) : (
                usedBuses.map((busInfo, idx) => {
                  const bus = getBus(busInfo.id);
                  const outPeak = status.outputs[busInfo.id] ?? 0;
                  const isBusLive = running && outPeak > 0.01 && !bus.mute;
                  return (
                    <div
                      key={busInfo.id}
                      className={`group-box strip-card${appSettings.compactStrips ? ' compact' : ''}${isBusLive ? ' signal-live' : ''}${bus.mute ? ' muted-strip' : ''}`}
                    >
                      <div className="strip-card-head">
                        <span className="strong strip-card-title">{t.mixer.outputTitle(idx + 1)}</span>
                        <div className="strip-head-actions">
                          {busInfo.deviceId === VIRTUAL_OUTPUT_ID && (
                            <span className="strip-virtual-badge">Virtual</span>
                          )}
                          <button
                            type="button"
                            className="win-icon-btn small close"
                            title={t.mixer.deleteOutputTip}
                            aria-label={t.mixer.deleteOutputTip}
                            onClick={() => removeOutputBus(busInfo.id)}
                          >
                            ×
                          </button>
                        </div>
                      </div>

                      <input
                        type="text"
                        className="bus-name-input"
                        value={bus.label ?? busInfo.label}
                        placeholder={t.mixer.outputNamePlaceholder(idx + 1)}
                        title={t.mixer.renameBusTip}
                        onChange={(e) => updateBus(busInfo.id, { label: e.target.value })}
                      />

                      <select
                        className="select"
                        value={
                          busInfo.deviceId === VIRTUAL_OUTPUT_ID ||
                          outputs.some((d) => d.id === busInfo.deviceId)
                            ? busInfo.deviceId
                            : DEFAULT_OUTPUT_ID
                        }
                        title={t.mixer.selectSinkTip}
                        onChange={(e) => updateBus(busInfo.id, { deviceId: e.target.value })}
                      >
                        {outputs.map((dev) => (
                          <option key={dev.id} value={dev.id}>
                            {translateDeviceLabel(dev.label, t)}
                          </option>
                        ))}
                        <option value={VIRTUAL_OUTPUT_ID}>{t.mixer.virtualBus}</option>
                      </select>

                      <div className="strip-meter-meta">
                        <DbStrip
                          peak={outPeak}
                          faderDb={bus.gainDb}
                          onChangeFader={(db) => updateBus(busInfo.id, { gainDb: db })}
                          height={stripHeight}
                          showPeakHold={appSettings.showPeakHold}
                        />
                        <div className="strip-side-info">
                          <div className="side-stat">
                            <span className="info-label">{t.mixer.outStat}</span>
                            <span className="mono-sm">
                              {outPeak > 0.0001 ? `${toDb(outPeak).toFixed(1)}` : '-∞'}
                            </span>
                          </div>
                          <div className="side-stat">
                            <span className="info-label">{t.mixer.eqShort}</span>
                            <span className="mono-accent-sm">
                              {bus.eq.bypass ? t.mixer.byp : `${bus.eq.bands.length}b`}
                            </span>
                          </div>
                        </div>
                      </div>

                      <span className="mono">
                        {bus.gainDb >= 0 ? `+${bus.gainDb.toFixed(1)}` : bus.gainDb.toFixed(1)} dB
                      </span>

                      <div className="strip-controls">
                        <button
                          type="button"
                          className={`btn${bus.mute ? ' mute-active' : ''}`}
                          aria-pressed={bus.mute}
                          onClick={() => updateBus(busInfo.id, { mute: !bus.mute })}
                        >
                          {t.mixer.muteShort}
                        </button>
                        <button
                          type="button"
                          className="btn"
                          onClick={() => setOutputEqTarget({ id: busInfo.id, label: busInfo.label })}
                        >
                          {t.mixer.eqShort}
                        </button>
                        {copiedEq && (
                          <button
                            type="button"
                            className="btn"
                            title={t.mixer.pasteEqTip}
                            onClick={() => updateBus(busInfo.id, { eq: cloneEq(copiedEq) })}
                          >
                            {t.mixer.pasteEq}
                          </button>
                        )}
                      </div>
                    </div>
                  );
                })
              )}
            </div>
          </div>
        </>
      )}

      {activeTab === 'windows' && (
        <>
          <div className="notice-banner">{t.windowsTab.notice}</div>

          <div className="mixer-scroll">
            <div className="mixer-row">
              <div className={`group-box strip-card narrow${masterMute ? ' muted-strip' : ''}`}>
                <span className="strong truncate">{t.windowsTab.masterVolume}</span>
                <div className="windows-strip-body">
                  <DbStrip
                    peak={activeMasterPeak}
                    height={winStripHeight}
                    showPeakHold={appSettings.showPeakHold}
                  />
                  <RangeSlider
                    className="v-slider"
                    style={{ height: winStripHeight }}
                    min={0}
                    max={1}
                    step={0.01}
                    wheelStep={0.04}
                    value={masterVol}
                    resetValue={1}
                    onValueChange={setMasterVol}
                  />
                </div>
                <span className="mono">{Math.round(masterVol * 100)} %</span>
                <button
                  type="button"
                  className={`btn${masterMute ? ' mute-active' : ''}`}
                  aria-pressed={masterMute}
                  onClick={() => setMasterMute((m) => !m)}
                >
                  {t.windowsTab.mute}
                </button>
              </div>

              <div className={`group-box strip-card narrow${micMute ? ' muted-strip' : ''}`}>
                <span className="strong truncate">{t.windowsTab.microphone}</span>
                <div className="windows-strip-body">
                  <DbStrip
                    peak={activeMicPeak}
                    height={winStripHeight}
                    showPeakHold={appSettings.showPeakHold}
                  />
                  <RangeSlider
                    className="v-slider"
                    style={{ height: winStripHeight }}
                    min={0}
                    max={1}
                    step={0.01}
                    wheelStep={0.04}
                    value={micVol}
                    resetValue={1}
                    onValueChange={setMicVol}
                  />
                </div>
                <span className="mono">{Math.round(micVol * 100)} %</span>
                <button
                  type="button"
                  className={`btn${micMute ? ' mute-active' : ''}`}
                  aria-pressed={micMute}
                  onClick={() => setMicMute((m) => !m)}
                >
                  {t.windowsTab.mute}
                </button>
              </div>
            </div>
          </div>
        </>
      )}

      {activeTab === 'settings' && (
        <div className="settings-container">
          <div className="settings-subtabs-bar">
            <button
              type="button"
              className={`tab-btn${settingsSubTab === 'general' ? ' active' : ''}`}
              onClick={() => setSettingsSubTab('general')}
            >
              {t.settings.subTabs.general}
            </button>
            <button
              type="button"
              className={`tab-btn${settingsSubTab === 'vst' ? ' active' : ''}`}
              onClick={() => setSettingsSubTab('vst')}
            >
              {t.settings.subTabs.vst}
              {vstLibrary.plugins.length > 0 && (
                <span className="strip-fx-badge" style={{ marginLeft: 7 }}>
                  {vstLibrary.plugins.length}
                </span>
              )}
            </button>
            <button
              type="button"
              className={`tab-btn${settingsSubTab === 'updates' ? ' active' : ''}`}
              onClick={() => setSettingsSubTab('updates')}
            >
              {t.settings.subTabs.updates}
              {appSettings.lastUpdateVersion &&
                compareSemver(appSettings.lastUpdateVersion, APP_VERSION) > 0 && (
                  <span className="strip-fx-badge amber" style={{ marginLeft: 7 }}>
                    NEW
                  </span>
                )}
            </button>
            <button
              type="button"
              className={`tab-btn${settingsSubTab === 'license' ? ' active' : ''}`}
              onClick={() => setSettingsSubTab('license')}
            >
              {t.settings.subTabs.license}
            </button>
          </div>

          {settingsSubTab === 'vst' && (
            <VstImportPanel library={vstLibrary} onChange={setVstLibrary} />
          )}

          {settingsSubTab === 'updates' && (
            <UpdateCheckerPanel
              settings={appSettings}
              checking={checkingUpdates}
              statusMessage={updateStatusMessage}
              onChangeSchedule={(schedule) =>
                updateAppSetting('updateCheckSchedule', schedule)
              }
              onChangeChannel={(channel) => updateAppSetting('updateChannel', channel)}
              onCheckNow={() => void runUpdateCheck()}
              onClearHistory={() => {
                setAppSettings((prev) => ({
                  ...prev,
                  lastUpdateCheckAt: null,
                  lastUpdateVersion: null,
                  lastUpdateNotes: null,
                  lastUpdateUrl: null,
                }));
                setUpdateStatusMessage(t.updates.historyCleared);
              }}
            />
          )}

          {settingsSubTab === 'license' && (
            <LicensePanel
              acceptedAt={appSettings.licenseAcceptedAt}
              onToggleAccept={(accepted) =>
                updateAppSetting('licenseAcceptedAt', accepted ? Date.now() : null)
              }
            />
          )}

          {settingsSubTab === 'general' && (
            <div className="settings-scroll">
              <div className="settings-grid">
                {/* Language Card with scrollable tab list */}
                <section className="settings-card">
                  <div className="settings-card-head">
                    <div className="row" style={{ justifyContent: 'space-between', gap: 8 }}>
                      <h2 className="settings-card-title">{t.settings.languageCard.title}</h2>
                      <span className="strip-fx-badge">
                        {LANGUAGE_OPTIONS.find((l) => l.id === appSettings.language)?.nativeName ?? 'English'}
                      </span>
                    </div>
                    <span className="settings-card-sub">{t.settings.languageCard.subtitle}</span>
                  </div>

                  <div
                    className="language-scroll-tabs"
                    role="tablist"
                    aria-label={t.settings.languageCard.title}
                  >
                    {LANGUAGE_OPTIONS.map((opt) => {
                      const active = appSettings.language === opt.id;
                      return (
                        <button
                          key={opt.id}
                          type="button"
                          role="tab"
                          aria-selected={active}
                          className={`language-tab-btn${active ? ' active' : ''}`}
                          onClick={() => updateAppSetting('language', opt.id)}
                        >
                          <span className="language-code-badge">{opt.codeBadge}</span>
                          <div className="language-tab-meta">
                            <div className="language-tab-names">
                              <span className="language-native">{opt.nativeName}</span>
                              {opt.englishName !== opt.nativeName && (
                                <span className="language-english">({opt.englishName})</span>
                              )}
                            </div>
                            <span className="language-desc">{opt.description}</span>
                          </div>
                          {active && (
                            <span className="language-active-tag">
                              {t.settings.languageCard.currentLabel}
                            </span>
                          )}
                        </button>
                      );
                    })}
                  </div>

                  <span className="settings-row-desc">{t.settings.languageCard.scrollHint}</span>
                </section>
                {/* Card 1: Startup & Tray Behavior */}
                <section className="settings-card">
                  <div className="settings-card-head">
                    <h2 className="settings-card-title">{t.settings.startupCard.title}</h2>
                    <span className="settings-card-sub">{t.settings.startupCard.subtitle}</span>
                  </div>

                  <div className="settings-row">
                    <div className="settings-row-info">
                      <span className="settings-row-title">
                        {t.settings.startupCard.launchOnStartup}
                      </span>
                      <span className="settings-row-desc">
                        {t.settings.startupCard.launchOnStartupDesc}
                      </span>
                    </div>
                    <button
                      type="button"
                      className={`studio-switch${appSettings.launchOnStartup ? ' on' : ''}`}
                      onClick={() =>
                        updateAppSetting('launchOnStartup', !appSettings.launchOnStartup)
                      }
                      aria-pressed={appSettings.launchOnStartup}
                    >
                      <span className="studio-switch-knob" />
                    </button>
                  </div>

                  <div className="settings-row">
                    <div className="settings-row-info">
                      <span className="settings-row-title">
                        {t.settings.startupCard.autoStartEngine}
                      </span>
                      <span className="settings-row-desc">
                        {t.settings.startupCard.autoStartEngineDesc}
                      </span>
                    </div>
                    <button
                      type="button"
                      className={`studio-switch${appSettings.autoStartEngine ? ' on' : ''}`}
                      onClick={() =>
                        updateAppSetting('autoStartEngine', !appSettings.autoStartEngine)
                      }
                      aria-pressed={appSettings.autoStartEngine}
                    >
                      <span className="studio-switch-knob" />
                    </button>
                  </div>

                  <div className="settings-slider-block">
                    <div className="fx-setting-head">
                      <span className="settings-row-title">
                        {t.settings.startupCard.startupDelay}
                      </span>
                      <span className="fx-param-readout">
                        {appSettings.startupDelaySec === 0
                          ? t.settings.startupCard.instant
                          : `${appSettings.startupDelaySec} s`}
                      </span>
                    </div>
                    <RangeSlider
                      className="studio-h-slider"
                      min={0}
                      max={30}
                      step={1}
                      wheelStep={1}
                      value={appSettings.startupDelaySec}
                      resetValue={DEFAULT_APP_SETTINGS.startupDelaySec}
                      onValueChange={(v) => updateAppSetting('startupDelaySec', Math.round(v))}
                    />
                    <span className="settings-row-desc">
                      {t.settings.startupCard.startupDelayDesc}
                    </span>
                  </div>

                  <div className="settings-row">
                    <div className="settings-row-info">
                      <span className="settings-row-title">
                        {t.settings.startupCard.minimizeToTrayOnClose}
                      </span>
                      <span className="settings-row-desc">
                        {t.settings.startupCard.minimizeToTrayOnCloseDesc}
                      </span>
                    </div>
                    <button
                      type="button"
                      className={`studio-switch${appSettings.minimizeToTrayOnClose ? ' on' : ''}`}
                      onClick={() =>
                        updateAppSetting(
                          'minimizeToTrayOnClose',
                          !appSettings.minimizeToTrayOnClose,
                        )
                      }
                      aria-pressed={appSettings.minimizeToTrayOnClose}
                    >
                      <span className="studio-switch-knob" />
                    </button>
                  </div>

                  <div className="settings-row">
                    <div className="settings-row-info">
                      <span className="settings-row-title">
                        {t.settings.startupCard.startMinimizedToTray}
                      </span>
                      <span className="settings-row-desc">
                        {t.settings.startupCard.startMinimizedToTrayDesc}
                      </span>
                    </div>
                    <button
                      type="button"
                      className={`studio-switch${appSettings.startMinimizedToTray ? ' on' : ''}`}
                      disabled={!appSettings.minimizeToTrayOnClose}
                      onClick={() =>
                        updateAppSetting(
                          'startMinimizedToTray',
                          !appSettings.startMinimizedToTray,
                        )
                      }
                      aria-pressed={appSettings.startMinimizedToTray}
                    >
                      <span className="studio-switch-knob" />
                    </button>
                  </div>

                  <div className="row" style={{ marginTop: 4 }}>
                    <button
                      type="button"
                      className="btn"
                      onClick={() => setMinimizedToTray(true)}
                    >
                      {t.settings.startupCard.minimizeNow}
                    </button>
                  </div>
                </section>

                {/* Card 2: UI / UX Presets + Zoom Slider */}
                <section className="settings-card">
                  <div className="settings-card-head">
                    <div className="row" style={{ justifyContent: 'space-between' }}>
                      <h2 className="settings-card-title">{t.settings.uiCard.title}</h2>
                      {appSettings.uiPreset === 'custom' && (
                        <span className="strip-fx-badge">{t.settings.uiCard.customBadge}</span>
                      )}
                    </div>
                    <span className="settings-card-sub">{t.settings.uiCard.subtitle}</span>
                  </div>

                  <div className="presets-grid">
                    {UI_PRESETS.map((preset) => {
                      const isActive = appSettings.uiPreset === preset.id;
                      const presetLoc = t.settings.uiCard.presets[preset.id];
                      return (
                        <button
                          key={preset.id}
                          type="button"
                          className={`preset-card${isActive ? ' active' : ''}`}
                          onClick={() => applyUiPreset(preset)}
                        >
                          <div className="preset-card-top">
                            <span
                              className="preset-swatch"
                              style={{ background: preset.theme.tintHex }}
                            />
                            <span className="preset-name">{presetLoc.name}</span>
                            <span className="preset-meta mono-sm">
                              {t.theme.modes[preset.theme.mode]} ·{' '}
                              {Math.round(preset.theme.glassOpacity * 100)}%
                            </span>
                          </div>
                          <span className="preset-desc">{presetLoc.description}</span>
                        </button>
                      );
                    })}
                  </div>

                  {/* UI Zoom (Window Size) slider directly under UI/UX presets */}
                  <div className="settings-slider-block">
                    <div className="fx-setting-head">
                      <span className="settings-row-title">{t.settings.uiCard.zoomTitle}</span>
                      <div className="row" style={{ gap: 6 }}>
                        <span className="fx-param-readout">
                          {Math.round(appSettings.uiZoom * 100)}%
                        </span>
                        {Math.abs(appSettings.uiZoom - 1) > 0.01 && (
                          <button
                            type="button"
                            className="copy-mini-btn"
                            onClick={() => updateAppSetting('uiZoom', 1)}
                          >
                            100%
                          </button>
                        )}
                      </div>
                    </div>
                    <RangeSlider
                      className="studio-h-slider"
                      min={0.75}
                      max={1.35}
                      step={0.05}
                      wheelStep={0.05}
                      value={appSettings.uiZoom}
                      resetValue={1}
                      title={t.settings.uiCard.zoomSliderTip}
                      onValueChange={(v) => updateAppSetting('uiZoom', clampUiZoom(v))}
                    />
                    <span className="settings-row-desc">{t.settings.uiCard.zoomDesc}</span>
                  </div>
                </section>

                {/* Card 3: Hotkeys (Media Key Compatible) */}
                <section className="settings-card settings-card-wide">
                  <div className="settings-card-head">
                    <div className="row" style={{ justifyContent: 'space-between', flexWrap: 'wrap', gap: 8 }}>
                      <div>
                        <h2 className="settings-card-title">{t.settings.hotkeysCard.title}</h2>
                        <span className="settings-card-sub">{t.settings.hotkeysCard.subtitle}</span>
                      </div>
                      {lastTriggeredHotkey && (
                        <span className="strip-fx-badge">
                          {t.settings.hotkeysCard.lastPrefix} {lastTriggeredHotkey}
                        </span>
                      )}
                    </div>
                  </div>

                  <div className="hotkeys-toggles-grid">
                    <div className="settings-row">
                      <div className="settings-row-info">
                        <span className="settings-row-title">
                          {t.settings.hotkeysCard.enableHotkeys}
                        </span>
                        <span className="settings-row-desc">
                          {t.settings.hotkeysCard.enableHotkeysDesc}
                        </span>
                      </div>
                      <button
                        type="button"
                        className={`studio-switch${appSettings.hotkeysEnabled ? ' on' : ''}`}
                        onClick={() =>
                          updateAppSetting('hotkeysEnabled', !appSettings.hotkeysEnabled)
                        }
                        aria-pressed={appSettings.hotkeysEnabled}
                      >
                        <span className="studio-switch-knob" />
                      </button>
                    </div>

                    <div className="settings-row">
                      <div className="settings-row-info">
                        <span className="settings-row-title">
                          {t.settings.hotkeysCard.mediaSession}
                        </span>
                        <span className="settings-row-desc">
                          {t.settings.hotkeysCard.mediaSessionDesc}
                        </span>
                      </div>
                      <button
                        type="button"
                        className={`studio-switch${appSettings.mediaSessionEnabled ? ' on' : ''}`}
                        disabled={!appSettings.hotkeysEnabled}
                        onClick={() =>
                          updateAppSetting(
                            'mediaSessionEnabled',
                            !appSettings.mediaSessionEnabled,
                          )
                        }
                        aria-pressed={appSettings.mediaSessionEnabled}
                      >
                        <span className="studio-switch-knob" />
                      </button>
                    </div>
                  </div>

                  <div className="hotkeys-list">
                    {HOTKEY_ACTIONS.map((action) => {
                      const binding = appSettings.hotkeys[action.id] ?? '';
                      const isRecording = recordingHotkeyAction === action.id;
                      const isMedia = isMediaKeyBinding(binding);
                      const actionLoc = t.settings.hotkeysCard.actions[action.id];

                      return (
                        <div
                          key={action.id}
                          className={`hotkey-row${isRecording ? ' recording' : ''}`}
                        >
                          <div className="hotkey-action-info">
                            <span className="settings-row-title">{actionLoc.label}</span>
                            <span className="settings-row-desc">{actionLoc.description}</span>
                          </div>

                          <div className="hotkey-controls">
                            <span className={`hotkey-badge mono-sm${binding ? '' : ' empty'}`}>
                              {isMedia && (
                                <span className="media-tag">{t.settings.hotkeysCard.mediaTag}</span>
                              )}
                              {binding
                                ? formatBindingDisplay(binding)
                                : t.settings.hotkeysCard.unbound}
                            </span>

                            <button
                              type="button"
                              className={`btn${isRecording ? ' primary' : ''}`}
                              onClick={() =>
                                setRecordingHotkeyAction(isRecording ? null : action.id)
                              }
                            >
                              {isRecording
                                ? t.settings.hotkeysCard.pressKey
                                : t.settings.hotkeysCard.record}
                            </button>

                            <select
                              className="select hotkey-media-select"
                              value={MEDIA_KEY_PRESETS.some((m) => m.code === binding) ? binding : ''}
                              title={t.settings.hotkeysCard.mediaKeyTitle}
                              onChange={(e) => {
                                if (!e.target.value) return;
                                setAppSettings((prev) => ({
                                  ...prev,
                                  hotkeys: { ...prev.hotkeys, [action.id]: e.target.value },
                                }));
                                setRecordingHotkeyAction(null);
                              }}
                            >
                              <option value="">{t.settings.hotkeysCard.mediaKeyPlaceholder}</option>
                              {MEDIA_KEY_PRESETS.map((m) => (
                                <option key={m.code} value={m.code}>
                                  {t.settings.hotkeysCard.mediaPresets[m.code] ?? m.label}
                                </option>
                              ))}
                            </select>

                            {binding && (
                              <button
                                type="button"
                                className="win-icon-btn small close"
                                title={t.settings.hotkeysCard.clearHotkey}
                                onClick={() =>
                                  setAppSettings((prev) => ({
                                    ...prev,
                                    hotkeys: { ...prev.hotkeys, [action.id]: '' },
                                  }))
                                }
                              >
                                ×
                              </button>
                            )}
                          </div>
                        </div>
                      );
                    })}
                  </div>

                  <div className="row-wrap" style={{ justifyContent: 'space-between' }}>
                    <span className="settings-row-desc">
                      <strong>{t.settings.hotkeysCard.tipPrefix}</strong>{' '}
                      {t.settings.hotkeysCard.tipBody}
                    </span>
                    <button
                      type="button"
                      className="btn"
                      onClick={() => {
                        setAppSettings((prev) => ({
                          ...prev,
                          hotkeys: { ...DEFAULT_HOTKEYS },
                        }));
                        setRecordingHotkeyAction(null);
                        setLastTriggeredHotkey(t.settings.hotkeysCard.resetFeedback);
                      }}
                    >
                      {t.settings.hotkeysCard.resetDefaults}
                    </button>
                  </div>
                </section>

                {/* Card 4: Interface & Metering */}
                <section className="settings-card">
                  <div className="settings-card-head">
                    <h2 className="settings-card-title">{t.settings.interfaceCard.title}</h2>
                    <span className="settings-card-sub">{t.settings.interfaceCard.subtitle}</span>
                  </div>

                  <div className="settings-row">
                    <div className="settings-row-info">
                      <span className="settings-row-title">
                        {t.settings.interfaceCard.showTelemetryBar}
                      </span>
                      <span className="settings-row-desc">
                        {t.settings.interfaceCard.showTelemetryBarDesc}
                      </span>
                    </div>
                    <button
                      type="button"
                      className={`studio-switch${appSettings.showTelemetryBar ? ' on' : ''}`}
                      onClick={() =>
                        updateAppSetting('showTelemetryBar', !appSettings.showTelemetryBar, true)
                      }
                      aria-pressed={appSettings.showTelemetryBar}
                    >
                      <span className="studio-switch-knob" />
                    </button>
                  </div>

                  <div className="settings-row">
                    <div className="settings-row-info">
                      <span className="settings-row-title">
                        {t.settings.interfaceCard.showSignalPath}
                      </span>
                      <span className="settings-row-desc">
                        {t.settings.interfaceCard.showSignalPathDesc}
                      </span>
                    </div>
                    <button
                      type="button"
                      className={`studio-switch${appSettings.showSignalPath ? ' on' : ''}`}
                      onClick={() =>
                        updateAppSetting('showSignalPath', !appSettings.showSignalPath, true)
                      }
                      aria-pressed={appSettings.showSignalPath}
                    >
                      <span className="studio-switch-knob" />
                    </button>
                  </div>

                  <div className="settings-row">
                    <div className="settings-row-info">
                      <span className="settings-row-title">
                        {t.settings.interfaceCard.compactStrips}
                      </span>
                      <span className="settings-row-desc">
                        {t.settings.interfaceCard.compactStripsDesc}
                      </span>
                    </div>
                    <button
                      type="button"
                      className={`studio-switch${appSettings.compactStrips ? ' on' : ''}`}
                      onClick={() =>
                        updateAppSetting('compactStrips', !appSettings.compactStrips, true)
                      }
                      aria-pressed={appSettings.compactStrips}
                    >
                      <span className="studio-switch-knob" />
                    </button>
                  </div>

                  <div className="settings-row">
                    <div className="settings-row-info">
                      <span className="settings-row-title">
                        {t.settings.interfaceCard.showPeakHold}
                      </span>
                      <span className="settings-row-desc">
                        {t.settings.interfaceCard.showPeakHoldDesc}
                      </span>
                    </div>
                    <button
                      type="button"
                      className={`studio-switch${appSettings.showPeakHold ? ' on' : ''}`}
                      onClick={() =>
                        updateAppSetting('showPeakHold', !appSettings.showPeakHold, true)
                      }
                      aria-pressed={appSettings.showPeakHold}
                    >
                      <span className="studio-switch-knob" />
                    </button>
                  </div>

                  <div className="settings-row">
                    <div className="settings-row-info">
                      <span className="settings-row-title">
                        {t.settings.interfaceCard.persistMixerSetup}
                      </span>
                      <span className="settings-row-desc">
                        {t.settings.interfaceCard.persistMixerSetupDesc}
                      </span>
                    </div>
                    <button
                      type="button"
                      className={`studio-switch${appSettings.persistMixerSetup ? ' on' : ''}`}
                      onClick={() =>
                        updateAppSetting('persistMixerSetup', !appSettings.persistMixerSetup)
                      }
                      aria-pressed={appSettings.persistMixerSetup}
                    >
                      <span className="studio-switch-knob" />
                    </button>
                  </div>
                </section>

                {/* Card 5: Shortcuts & Maintenance */}
                <section className="settings-card">
                  <div className="settings-card-head">
                    <h2 className="settings-card-title">{t.settings.maintenanceCard.title}</h2>
                    <span className="settings-card-sub">{t.settings.maintenanceCard.subtitle}</span>
                  </div>

                  <div className="settings-tips-list">
                    <div className="settings-tip-item">
                      <span className="mono-accent-sm">
                        {t.settings.maintenanceCard.scrollWheel}
                      </span>
                      <span>{t.settings.maintenanceCard.scrollWheelDesc}</span>
                    </div>
                    <div className="settings-tip-item">
                      <span className="mono-accent-sm">
                        {t.settings.maintenanceCard.doubleClick}
                      </span>
                      <span>{t.settings.maintenanceCard.doubleClickDesc}</span>
                    </div>
                    <div className="settings-tip-item">
                      <span className="mono-accent-sm">
                        {t.settings.maintenanceCard.copyPaste}
                      </span>
                      <span>{t.settings.maintenanceCard.copyPasteDesc}</span>
                    </div>
                    <div className="settings-tip-item">
                      <span className="mono-accent-sm">
                        {t.settings.maintenanceCard.windowEdges}
                      </span>
                      <span>{t.settings.maintenanceCard.windowEdgesDesc}</span>
                    </div>
                  </div>

                  <div className="row-wrap" style={{ marginTop: 'auto', paddingTop: 6 }}>
                    <button
                      type="button"
                      className="btn"
                      onClick={() => {
                        setAppSettings(DEFAULT_APP_SETTINGS);
                        setTheme(DEFAULT_THEME);
                        setSettingsFeedback(t.settings.maintenanceCard.resetSettingsFeedback);
                      }}
                    >
                      {t.settings.maintenanceCard.resetSettingsBtn}
                    </button>
                    <button
                      type="button"
                      className="btn"
                      onClick={() => {
                        clearSavedMixerSetup();
                        setSetup(createDefaultSetup(inputs, outputs));
                        setFxRackState(null);
                        setOutputEqTarget(null);
                        setSettingsFeedback(t.settings.maintenanceCard.clearSetupFeedback);
                      }}
                    >
                      {t.settings.maintenanceCard.clearSetupBtn}
                    </button>
                  </div>

                  {settingsFeedback && <div className="notice-banner">{settingsFeedback}</div>}
                </section>
              </div>
            </div>
          )}
        </div>
      )}

      {/* Unified per-input 7-node FX & EQ rack */}
      {fxRackState && activeRackRoute && (
        <FxRackWindow
          routeTitle={t.fxRack.inputRouteTitle(
            activeRackIndex + 1,
            translateDeviceLabel(activeRackRoute.inputLabel, t),
          )}
          routeOptions={setup.routes.map((r, i) => ({
            id: r.id,
            index: i,
            label: `${t.mixer.inShort(i + 1)}: ${translateDeviceLabel(r.inputLabel, t)}`,
          }))}
          activeRouteId={activeRackRoute.id}
          onSelectRoute={(id) => openFxRack(id)}
          useFx={activeRackRoute.useFx}
          onToggleGlobalBypass={() =>
            updateRoute(activeRackRoute.id, { useFx: !activeRackRoute.useFx })
          }
          nodes={activeRackRoute.fxNodes}
          selectedNodeId={fxRackState.selectedNodeId}
          onSelectNode={(id) =>
            setFxRackState((prev) => (prev ? { ...prev, selectedNodeId: id } : null))
          }
          onChangeNodes={(fxNodes: FxNode[]) => updateRoute(activeRackRoute.id, { fxNodes })}
          nodeMeters={status.nodeMeters[activeRackRoute.id] ?? {}}
          blockLatencyMs={status.blockLatencyMs}
          baseLatencyMs={status.baseLatencyMs}
          outputLatencyMs={status.outputLatencyMs}
          sampleRate={status.sampleRate}
          copiedEq={copiedEq}
          onCopyEq={handleCopyEq}
          onPasteEq={handlePasteEq}
          onCopyRouteScope={copyRouteScope}
          onCopySingleNodeTo={copySingleNodeTo}
          onClose={() => setFxRackState(null)}
        />
      )}

      {/* Output bus EQ window with 8-way resizing */}
      {outputEqTarget && (
        <FloatingWindow
          title={t.fxRack.outputEqTitle(translateDeviceLabel(outputEqTarget.label, t))}
          initialWidth={900}
          initialHeight={600}
          minWidth={520}
          minHeight={420}
          className="studio-window"
          headerLeft={<span className="studio-accent-bar" />}
          onClose={() => setOutputEqTarget(null)}
        >
          <div style={{ padding: 14, flex: 1, minHeight: 0, display: 'flex', flexDirection: 'column' }}>
            <EqEditorPanel
              eq={getBus(outputEqTarget.id).eq}
              sampleRate={status.sampleRate}
              copiedEq={copiedEq}
              onCopyEq={handleCopyEq}
              onPasteEq={handlePasteEq}
              onChange={(eq) => updateBus(outputEqTarget.id, { eq })}
            />
          </div>
        </FloatingWindow>
      )}
      </div>

      {/* Floating System Tray Dock when minimized */}
      {minimizedToTray && (
        <div
          className="tray-dock"
          onDoubleClick={() => setMinimizedToTray(false)}
          title={t.trayDock.doubleClickTip}
        >
          <div className="tray-dock-info">
            <span className={`status-dot${running ? ' accent' : startupCountdown !== null ? ' amber' : ''}`} />
            <div className="tray-dock-text">
              <span className="tray-dock-title">{t.trayDock.title}</span>
              <span className="tray-dock-sub mono-sm">
                {startupCountdown !== null
                  ? t.trayDock.startingIn(startupCountdown)
                  : running
                    ? `${t.trayDock.running} · ${activeMasterPeak > 0.0001 ? `${toDb(activeMasterPeak).toFixed(1)} dB` : '-∞ dB'}`
                    : t.trayDock.stopped}
              </span>
            </div>
          </div>

          <div className="tray-dock-actions">
            <button
              type="button"
              className={`btn${running ? ' active-danger' : ' primary'}`}
              onClick={() => void toggleEngine()}
            >
              {running ? t.trayDock.stop : t.trayDock.start}
            </button>
            <button
              type="button"
              className={`btn${masterMute ? ' mute-active' : ''}`}
              aria-pressed={masterMute}
              onClick={() => setMasterMute((m) => !m)}
            >
              {masterMute ? t.trayDock.unmute : t.trayDock.mute}
            </button>
            <button
              type="button"
              className="btn primary"
              onClick={() => setMinimizedToTray(false)}
            >
              {t.trayDock.restore}
            </button>
          </div>
        </div>
      )}

      {contextMenu && (
        <div
          className="desktop-context-menu"
          role="menu"
          style={{ left: `${contextMenu.x}px`, top: `${contextMenu.y}px` }}
          onMouseDown={(e) => e.stopPropagation()}
          onContextMenu={(e) => e.preventDefault()}
        >
          <button
            type="button"
            role="menuitem"
            className={`desktop-ctx-item${running ? ' danger' : ''}`}
            onClick={() => {
              setContextMenu(null);
              void toggleEngine();
            }}
          >
            <span>{running ? t.trayDock.stop : t.trayDock.start}</span>
          </button>
          <button
            type="button"
            role="menuitem"
            className={`desktop-ctx-item${masterMute ? ' active' : ''}`}
            onClick={() => {
              setContextMenu(null);
              setMasterMute((m) => !m);
            }}
          >
            <span>{masterMute ? t.trayDock.unmute : t.trayDock.mute}</span>
          </button>
          <div className="desktop-ctx-sep" />
          <button
            type="button"
            role="menuitem"
            className="desktop-ctx-item"
            onClick={() => {
              setContextMenu(null);
              setActiveTab('mixer');
              openAddChannelModal('input');
            }}
          >
            <span>{t.mixer.addInput}</span>
          </button>
          <button
            type="button"
            role="menuitem"
            className="desktop-ctx-item"
            onClick={() => {
              setContextMenu(null);
              setActiveTab('mixer');
              openAddChannelModal('output');
            }}
          >
            <span>{t.mixer.addOutput}</span>
          </button>
          <div className="desktop-ctx-sep" />
          <button
            type="button"
            role="menuitem"
            className={`desktop-ctx-item${activeTab === 'mixer' ? ' active' : ''}`}
            onClick={() => {
              setContextMenu(null);
              setActiveTab('mixer');
            }}
          >
            <span>{t.tabs.mixer}</span>
          </button>
          <button
            type="button"
            role="menuitem"
            className={`desktop-ctx-item${activeTab === 'windows' ? ' active' : ''}`}
            onClick={() => {
              setContextMenu(null);
              setActiveTab('windows');
            }}
          >
            <span>{t.tabs.windows}</span>
          </button>
          <button
            type="button"
            role="menuitem"
            className={`desktop-ctx-item${activeTab === 'settings' ? ' active' : ''}`}
            onClick={() => {
              setContextMenu(null);
              setActiveTab('settings');
            }}
          >
            <span>{t.tabs.settings}</span>
          </button>
          <div className="desktop-ctx-sep" />
          <button
            type="button"
            role="menuitem"
            className="desktop-ctx-item"
            onClick={() => {
              setContextMenu(null);
              setShowThemeMenu((v) => !v);
            }}
          >
            <span>{t.theme.button}</span>
          </button>
          <button
            type="button"
            role="menuitem"
            className="desktop-ctx-item"
            onClick={() => {
              setContextMenu(null);
              setAppSettings((prev) => ({ ...prev, uiZoom: 1 }));
            }}
          >
            <span>Reset Zoom</span>
            <span className="desktop-ctx-shortcut">100%</span>
          </button>
          {isDesktop && (
            <>
              <div className="desktop-ctx-sep" />
              <button
                type="button"
                role="menuitem"
                className="desktop-ctx-item"
                onClick={() => {
                  setContextMenu(null);
                  desktopHideToTray();
                }}
              >
                <span>Minimize to Tray</span>
              </button>
              <button
                type="button"
                role="menuitem"
                className="desktop-ctx-item danger"
                onClick={() => {
                  setContextMenu(null);
                  desktopQuit();
                }}
              >
                <span>Quit</span>
              </button>
            </>
          )}
        </div>
      )}

      {channelModal && (
        <div
          className="channel-modal-backdrop"
          role="dialog"
          aria-modal="true"
          onMouseDown={() => setChannelModal(null)}
        >
          <div className="channel-modal" onMouseDown={(e) => e.stopPropagation()}>
            <div className="channel-modal-head">
              <span className="channel-modal-title">
                {channelModal.kind === 'input' ? 'Add Input Channel' : 'Add Output Channel'}
              </span>
              <button
                type="button"
                className="win-icon-btn small close"
                aria-label="Close"
                onClick={() => setChannelModal(null)}
              >
                ×
              </button>
            </div>

            <div className="channel-type-grid">
              <button
                type="button"
                className={`channel-type-card${channelModal.mode === 'hardware' ? ' active' : ''}`}
                onClick={() =>
                  setChannelModal((prev) =>
                    prev
                      ? {
                          ...prev,
                          mode: 'hardware',
                          deviceId:
                            prev.kind === 'input'
                              ? inputs[0]?.id ?? DEFAULT_INPUT_ID
                              : outputs[0]?.id ?? DEFAULT_OUTPUT_ID,
                        }
                      : null,
                  )
                }
              >
                <span className="channel-type-name">Hardware Device</span>
                <span className="channel-type-desc">
                  {channelModal.kind === 'input'
                    ? 'Physical microphone, line-in, or test signal.'
                    : 'Physical speakers, headset, or audio interface.'}
                </span>
              </button>

              <button
                type="button"
                className={`channel-type-card${channelModal.mode === 'virtual' ? ' active' : ''}`}
                onClick={() =>
                  setChannelModal((prev) =>
                    prev
                      ? {
                          ...prev,
                          mode: 'virtual',
                          deviceId:
                            prev.kind === 'input' ? VIRTUAL_INPUT_ID : VIRTUAL_OUTPUT_ID,
                        }
                      : null,
                  )
                }
              >
                <span className="channel-type-name">Virtual Channel</span>
                <span className="channel-type-desc">
                  {channelModal.kind === 'input'
                    ? 'Internal virtual input or bus-to-input feed.'
                    : 'Software bus with EQ that can feed other channels.'}
                </span>
              </button>
            </div>

            <label className="channel-modal-field">
              <span className="channel-modal-label">Channel Name (optional)</span>
              <input
                type="text"
                className="bus-name-input"
                autoFocus
                value={channelModal.name}
                placeholder={
                  channelModal.kind === 'input'
                    ? channelModal.mode === 'virtual'
                      ? `Virtual Input ${setup.routes.filter((r) => isVirtualInputId(r.inputId)).length + 1}`
                      : 'Microphone / Aux'
                    : channelModal.mode === 'virtual'
                      ? `Virtual Output ${Object.values(setup.buses).filter((b) => b.deviceId === VIRTUAL_OUTPUT_ID).length + 1}`
                      : t.mixer.outputNamePlaceholder(usedBuses.length + 1)
                }
                onChange={(e) =>
                  setChannelModal((prev) => (prev ? { ...prev, name: e.target.value } : null))
                }
                onKeyDown={(e) => {
                  if (e.key === 'Enter') confirmAddChannel();
                }}
              />
            </label>

            {channelModal.kind === 'input' && channelModal.mode === 'hardware' && (
              <label className="channel-modal-field">
                <span className="channel-modal-label">Input Device</span>
                <select
                  className="select"
                  value={channelModal.deviceId}
                  onChange={(e) =>
                    setChannelModal((prev) => (prev ? { ...prev, deviceId: e.target.value } : null))
                  }
                >
                  {inputs.map((dev) => (
                    <option key={dev.id} value={dev.id}>
                      {translateDeviceLabel(dev.label, t)}
                    </option>
                  ))}
                </select>
              </label>
            )}

            {channelModal.kind === 'input' && channelModal.mode === 'virtual' && (
              <label className="channel-modal-field">
                <span className="channel-modal-label">Virtual Source</span>
                <select
                  className="select"
                  value={channelModal.deviceId}
                  onChange={(e) =>
                    setChannelModal((prev) => (prev ? { ...prev, deviceId: e.target.value } : null))
                  }
                >
                  <option value={VIRTUAL_INPUT_ID}>Silent Virtual Input</option>
                  {usedBuses
                    .filter((bus) => bus.id !== channelModal.outputBusId)
                    .map((bus) => (
                      <option
                        key={`${VIRTUAL_BUS_PREFIX}${bus.id}`}
                        value={`${VIRTUAL_BUS_PREFIX}${bus.id}`}
                      >
                        Feed from Output: {translateDeviceLabel(bus.label, t)}
                      </option>
                    ))}
                </select>
              </label>
            )}

            {channelModal.kind === 'input' && (
              <label className="channel-modal-field">
                <span className="channel-modal-label">Send to Output Bus</span>
                <select
                  className="select"
                  value={channelModal.outputBusId}
                  onChange={(e) =>
                    setChannelModal((prev) => {
                      if (!prev) return null;
                      const nextOut = e.target.value;
                      const resetSelf =
                        prev.mode === 'virtual' &&
                        getVirtualSourceBusId(prev.deviceId) === nextOut;
                      return {
                        ...prev,
                        outputBusId: nextOut,
                        deviceId: resetSelf ? VIRTUAL_INPUT_ID : prev.deviceId,
                      };
                    })
                  }
                >
                  <option value="">{t.mixer.unassignedOutput}</option>
                  {usedBuses.map((bus) => (
                    <option key={bus.id} value={bus.id}>
                      {translateDeviceLabel(bus.label, t)}
                    </option>
                  ))}
                </select>
              </label>
            )}

            {channelModal.kind === 'output' && channelModal.mode === 'hardware' && (
              <label className="channel-modal-field">
                <span className="channel-modal-label">Output Device</span>
                <select
                  className="select"
                  value={channelModal.deviceId}
                  onChange={(e) =>
                    setChannelModal((prev) => (prev ? { ...prev, deviceId: e.target.value } : null))
                  }
                >
                  {outputs.map((dev) => (
                    <option key={dev.id} value={dev.id}>
                      {translateDeviceLabel(dev.label, t)}
                    </option>
                  ))}
                </select>
              </label>
            )}

            {channelModal.mode === 'virtual' && (
              <div className="channel-modal-note">
                Virtual channels route audio internally inside the mixer with full FX, EQ, and
                metering. To expose them to Windows apps (Discord, OBS, games), install a virtual
                cable driver such as VB-CABLE and select it as a hardware device.
              </div>
            )}

            <div className="channel-modal-actions">
              <button type="button" className="btn" onClick={() => setChannelModal(null)}>
                Cancel
              </button>
              <button type="button" className="btn primary" onClick={confirmAddChannel}>
                {channelModal.mode === 'virtual'
                  ? `Create Virtual ${channelModal.kind === 'input' ? 'Input' : 'Output'}`
                  : `Add ${channelModal.kind === 'input' ? 'Input' : 'Output'}`}
              </button>
            </div>
          </div>
        </div>
      )}
    </I18nProvider>
  );
};
