import React, { useEffect, useMemo, useRef, useState } from 'react';
import {
  cloneFxNode,
  computeChainDspLatencyMs,
  createNode,
  FX_NODE_META,
  FxNode,
  FxNodeKind,
  FxParamDef,
  ParamTier,
} from '../audio/fx';
import { NodeMeterState } from '../audio/plugins';
import { EqConfig } from '../audio/eq';
import { TranslationDict, useI18n } from '../i18n';
import { EqEditorPanel } from './EqEditorPanel';
import { FloatingWindow } from './FloatingWindow';
import {
  ChorusViz,
  CompressorViz,
  DeEsserViz,
  FlangerViz,
  GainViz,
  LimiterViz,
  NoiseSuppressionViz,
  PhaserViz,
  StereoImagerViz,
  TransientViz,
  WidenerViz,
} from './FxVisualizers';
import { RangeSlider } from './RangeSlider';

const TIER_COLORS: Record<ParamTier, string> = {
  beginner: 'var(--tier-beginner)',
  intermediate: 'var(--tier-intermediate)',
  advanced: 'var(--tier-advanced)',
};

interface DspCatalogEntry {
  kind: FxNodeKind;
  keywords: string;
}

interface DspCatalogGroup {
  id: string;
  label: string;
  items: DspCatalogEntry[];
}

const DSP_CATALOG_GROUPS: DspCatalogGroup[] = [
  {
    id: 'utility',
    label: 'UTILITY',
    items: [
      {
        kind: 'noise_suppression',
        keywords: 'noise fan typing hum background hiss gate cleanup voice',
      },
      {
        kind: 'gain',
        keywords: 'volume level pan balance stereo mono phase polarity boost trim',
      },
    ],
  },
  {
    id: 'dynamics',
    label: 'DYNAMICS',
    items: [
      {
        kind: 'compressor',
        keywords: 'even volume loud quiet dynamics vocal punch ratio threshold',
      },
      {
        kind: 'limiter',
        keywords: 'ceiling clip distortion loud peak safety brickwall',
      },
      {
        kind: 'de_esser',
        keywords: 'harsh s sh sibilance t essay soften treble vocal',
      },
      {
        kind: 'transient',
        keywords: 'attack sustain sharp soft punch snap onset word body',
      },
    ],
  },
  {
    id: 'eq_filter',
    label: 'EQ & FILTER',
    items: [
      {
        kind: 'eq',
        keywords: 'equalizer bass mid treble tone filter bell shelf highpass lowpass',
      },
    ],
  },
  {
    id: 'modulation',
    label: 'MODULATION',
    items: [
      {
        kind: 'chorus',
        keywords: 'thicken detune shimmer double voice lfo wide lush',
      },
      {
        kind: 'flanger',
        keywords: 'jet plane whoosh sweep comb metallic feedback lfo',
      },
      {
        kind: 'phaser',
        keywords: 'swirl sweep allpass notch phase filter space lfo',
      },
    ],
  },
  {
    id: 'stereo_space',
    label: 'STEREO & SPACE',
    items: [
      {
        kind: 'stereo_imager',
        keywords: 'mid side width mono bass balance image spread field',
      },
      {
        kind: 'widener',
        keywords: 'haas wide stereo spread space delay dimension bigger',
      },
    ],
  },
];

function formatNodeCardTitle(raw: string): string {
  // Keep non-Latin scripts untouched (CJK, etc.) and keep short acronyms uppercase
  if (/[^\u0000-\u024f\s\-/&()]/.test(raw)) return raw;
  return raw
    .split(/(\s|-)/)
    .map((part) => {
      if (!part || /^[\s-]$/.test(part)) return part;
      const upper = part.toUpperCase();
      if (['EQ', 'FX', 'DSP', 'LFO', 'M/S'].includes(upper)) return upper;
      return part.charAt(0).toUpperCase() + part.slice(1).toLowerCase();
    })
    .join('');
}

function formatParamValue(
  def: FxParamDef,
  val: number,
  t: TranslationDict,
  overrideToggleLabels?: [string, string],
): string {
  if (def.kind === 'toggle') {
    const labels = overrideToggleLabels ?? def.toggleLabels ?? ['Off', 'On'];
    return val > 0.5 ? labels[1] : labels[0];
  }
  if (def.key === 'pan') {
    if (Math.abs(val) < 0.02) return t.fxRack.center;
    return val < 0 ? `${Math.round(-val * 100)} L` : `${Math.round(val * 100)} R`;
  }
  if (def.unit === 'Hz') {
    return val >= 1000 ? `${Math.round(val)} Hz` : `${val.toFixed(1)} Hz`;
  }
  if (def.unit === '%') {
    return `${val.toFixed(2)} %`;
  }
  if (def.unit === 'ms') {
    return val < 10 ? `${val.toFixed(1)} ms` : `${Math.round(val)} ms`;
  }
  if (def.unit === ':1') {
    return `${val.toFixed(1)}:1`;
  }
  if (def.unit === 'x') {
    return `${val.toFixed(2)} x`;
  }
  if (def.unit === 'dB') {
    return `${val.toFixed(1)} dB`;
  }
  return val.toFixed(1);
}

function getParamResetValue(def: FxParamDef): number {
  if ((def.min < 0 && def.max > 0) || def.key === 'makeup') {
    return 0;
  }
  return def.defaultValue;
}

interface FxRackWindowProps {
  routeTitle: string;
  routeOptions: Array<{ id: string; index: number; label: string }>;
  activeRouteId: string;
  onSelectRoute: (id: string) => void;
  useFx: boolean;
  onToggleGlobalBypass: () => void;
  nodes: FxNode[];
  selectedNodeId: string | null;
  onSelectNode: (id: string) => void;
  onChangeNodes: (next: FxNode[]) => void;
  nodeMeters: Record<string, NodeMeterState>;
  blockLatencyMs: number;
  baseLatencyMs: number;
  outputLatencyMs: number;
  sampleRate: number;
  copiedEq: EqConfig | null;
  onCopyEq: (eq: EqConfig) => void;
  onPasteEq: () => EqConfig | null;
  onCopyRouteScope: (
    fromRouteId: string,
    targetRouteId: string | 'all',
    scope: 'all' | 'fx' | 'eq',
  ) => void;
  onCopySingleNodeTo: (node: FxNode, targetRouteId: string | 'all') => void;
  onClose: () => void;
}

export const FxRackWindow: React.FC<FxRackWindowProps> = ({
  routeTitle,
  routeOptions,
  activeRouteId,
  onSelectRoute,
  useFx,
  onToggleGlobalBypass,
  nodes,
  selectedNodeId,
  onSelectNode,
  onChangeNodes,
  nodeMeters,
  blockLatencyMs,
  baseLatencyMs,
  outputLatencyMs,
  sampleRate,
  copiedEq,
  onCopyEq,
  onPasteEq,
  onCopyRouteScope,
  onCopySingleNodeTo,
  onClose,
}) => {
  const { t } = useI18n();
  const [showAddMenu, setShowAddMenu] = useState(false);
  const [dspSearch, setDspSearch] = useState('');
  const [showCopyMenu, setShowCopyMenu] = useState(false);
  const [copiedSingleNode, setCopiedSingleNode] = useState<FxNode | null>(null);
  const [dragIdx, setDragIdx] = useState<number | null>(null);
  const [dragOverIdx, setDragOverIdx] = useState<number | null>(null);
  const [openTiers, setOpenTiers] = useState<Record<ParamTier, boolean>>({
    beginner: true,
    intermediate: true,
    advanced: true,
  });
  const [showTransientDisplay, setShowTransientDisplay] = useState(true);
  const addBtnRef = useRef<HTMLButtonElement | null>(null);
  const addPanelRef = useRef<HTMLDivElement | null>(null);
  const dspSearchRef = useRef<HTMLInputElement | null>(null);
  const copyWrapRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (showAddMenu) {
      setDspSearch('');
      const raf = requestAnimationFrame(() => dspSearchRef.current?.focus());
      return () => cancelAnimationFrame(raf);
    }
  }, [showAddMenu]);

  useEffect(() => {
    if (!showAddMenu && !showCopyMenu) return;
    const onPointerDown = (e: PointerEvent) => {
      const target = e.target as Node;
      if (
        showAddMenu &&
        addPanelRef.current &&
        !addPanelRef.current.contains(target) &&
        !(addBtnRef.current && addBtnRef.current.contains(target))
      ) {
        setShowAddMenu(false);
      }
      if (showCopyMenu && copyWrapRef.current && !copyWrapRef.current.contains(target)) {
        setShowCopyMenu(false);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        setShowAddMenu(false);
        setShowCopyMenu(false);
      }
    };
    window.addEventListener('pointerdown', onPointerDown);
    window.addEventListener('keydown', onKeyDown);
    return () => {
      window.removeEventListener('pointerdown', onPointerDown);
      window.removeEventListener('keydown', onKeyDown);
    };
  }, [showAddMenu, showCopyMenu]);

  const activeNodeKinds = useMemo(() => new Set(nodes.map((n) => n.kind)), [nodes]);

  const filteredCatalogGroups = useMemo(() => {
    const q = dspSearch.trim().toLowerCase();
    if (!q) return DSP_CATALOG_GROUPS;
    return DSP_CATALOG_GROUPS.map((group) => ({
      ...group,
      items: group.items.filter((item) => {
        const loc = t.fxRack.nodes[item.kind];
        const haystack = [
          group.label,
          item.kind,
          item.keywords,
          loc?.name ?? '',
          loc?.description ?? '',
        ]
          .join(' ')
          .toLowerCase();
        return haystack.includes(q);
      }),
    })).filter((g) => g.items.length > 0);
  }, [dspSearch, t]);

  const selectedNode = nodes.find((n) => n.id === selectedNodeId) ?? nodes[0] ?? null;
  const meta = selectedNode ? FX_NODE_META[selectedNode.kind] : null;
  const nodeLoc = selectedNode ? t.fxRack.nodes[selectedNode.kind] : null;
  const dspLatencyMs = computeChainDspLatencyMs(nodes, useFx);
  const estTotalLatencyMs = dspLatencyMs + blockLatencyMs + baseLatencyMs + outputLatencyMs;
  const otherRoutes = routeOptions.filter((r) => r.id !== activeRouteId);

  const updateNode = (id: string, updater: (n: FxNode) => FxNode) => {
    onChangeNodes(nodes.map((n) => (n.id === id ? updater(n) : n)));
  };

  const setParam = (id: string, key: string, value: number) => {
    updateNode(id, (n) => ({ ...n, params: { ...n.params, [key]: value } }));
  };

  const setEq = (id: string, eq: EqConfig) => {
    updateNode(id, (n) => ({ ...n, eq }));
  };

  const removeNode = (id: string) => {
    const next = nodes.filter((n) => n.id !== id);
    onChangeNodes(next);
    if (selectedNodeId === id && next[0]) {
      onSelectNode(next[0].id);
    }
  };

  const addNode = (kind: FxNodeKind) => {
    const created = createNode(kind);
    onChangeNodes([...nodes, created]);
    onSelectNode(created.id);
    setShowAddMenu(false);
  };

  const reorderNodes = (from: number, to: number) => {
    if (from === to || from < 0 || to < 0) return;
    const copy = [...nodes];
    const [moved] = copy.splice(from, 1);
    copy.splice(to, 0, moved);
    onChangeNodes(copy);
  };

  const toggleTier = (tier: ParamTier) => {
    setOpenTiers((prev) => ({ ...prev, [tier]: !prev[tier] }));
  };

  const renderParamControl = (node: FxNode, def: FxParamDef) => {
    const val = node.params[def.key] ?? def.defaultValue;
    const toSliderVal = (v: number) =>
      def.log
        ? Math.log(Math.max(v, def.min) / def.min) / Math.log(def.max / def.min)
        : v;
    const fromSliderVal = (s: number) =>
      def.log ? def.min * Math.pow(def.max / def.min, s) : s;
    const resetVal = getParamResetValue(def);
    const paramLoc = t.fxRack.nodes[node.kind]?.params[def.key];
    const label = paramLoc?.label ?? def.label;
    const description = paramLoc?.description ?? def.description;
    const formattedVal = formatParamValue(def, val, t, paramLoc?.toggleLabels);
    const formattedReset = formatParamValue(def, resetVal, t, paramLoc?.toggleLabels);

    return (
      <div key={def.key} className="fx-setting-item">
        <div className="fx-setting-head">
          <div className="row" style={{ gap: 6 }}>
            <span className="fx-param-label">{label}</span>
            <span className="info-dot" title={description}>
              i
            </span>
          </div>
          <span className="fx-param-readout">{formattedVal}</span>
        </div>

        {def.kind === 'toggle' ? (
          <button
            type="button"
            className={`studio-switch${val > 0.5 ? ' on' : ''}`}
            onClick={() => setParam(node.id, def.key, val > 0.5 ? 0 : 1)}
            aria-pressed={val > 0.5}
          >
            <span className="studio-switch-knob" />
          </button>
        ) : (
          <RangeSlider
            className="studio-h-slider"
            min={def.log ? 0 : def.min}
            max={def.log ? 1 : def.max}
            step={def.log ? 0.001 : def.step}
            wheelStep={def.log ? 0.02 : undefined}
            value={toSliderVal(val)}
            resetValue={toSliderVal(resetVal)}
            title={t.fxRack.sliderTooltip(formattedReset)}
            onValueChange={(sv) => setParam(node.id, def.key, fromSliderVal(sv))}
          />
        )}

        <div className="fx-param-desc">{description}</div>
      </div>
    );
  };

  const renderTierSection = (node: FxNode, tier: ParamTier, defs: FxParamDef[]) => {
    if (defs.length === 0) return null;
    const tierLoc = t.fxRack.tiers[tier];
    const color = TIER_COLORS[tier];
    const open = openTiers[tier];
    const isTransientGrid = node.kind === 'transient' && tier === 'beginner';

    return (
      <div key={tier} className="tier-section">
        <button type="button" className="tier-header" onClick={() => toggleTier(tier)}>
          <span className="tier-arrow">{open ? '⌄' : '›'}</span>
          <span className="tier-dot" style={{ background: color }} />
          <span className="tier-title" style={{ color }}>
            {tierLoc.label}
          </span>
          <span className="tier-sub">{tierLoc.sub}</span>
        </button>
        {open && (
          <div className={isTransientGrid ? 'tier-grid-3' : 'tier-list'}>
            {defs.map((d) => renderParamControl(node, d))}
          </div>
        )}
      </div>
    );
  };

  return (
    <FloatingWindow
      title={routeTitle}
      initialWidth={1080}
      initialHeight={720}
      minWidth={680}
      minHeight={460}
      className="studio-window"
      headerLeft={<span className="studio-accent-bar" />}
      headerRight={
        <div className="row" style={{ gap: 6 }}>
          <select
            className="studio-header-select"
            value={activeRouteId}
            onChange={(e) => onSelectRoute(e.target.value)}
          >
            {routeOptions.map((opt) => (
              <option key={opt.id} value={opt.id}>
                {opt.label}
              </option>
            ))}
          </select>

          <div className="copy-menu-wrap" ref={copyWrapRef}>
            <button
              type="button"
              className={`studio-pill-btn${showCopyMenu ? ' active' : ''}`}
              onClick={() => setShowCopyMenu((v) => !v)}
              title={t.fxRack.copyMenuTip}
            >
              {t.fxRack.copyMenuBtn}
            </button>

            {showCopyMenu && (
              <div className="copy-popover">
                {selectedNode && nodeLoc && (
                  <>
                    <div className="copy-section-label">
                      {t.fxRack.selectedNode(nodeLoc.shortName)}
                    </div>
                    <button
                      type="button"
                      className="copy-menu-item"
                      onClick={() => {
                        setCopiedSingleNode(cloneFxNode(selectedNode));
                        setShowCopyMenu(false);
                      }}
                    >
                      {t.fxRack.copyNodeSettings(nodeLoc.name)}
                    </button>
                    {copiedSingleNode && copiedSingleNode.kind === selectedNode.kind && (
                      <button
                        type="button"
                        className="copy-menu-item accent"
                        onClick={() => {
                          const pasted = cloneFxNode(copiedSingleNode, selectedNode.id);
                          onChangeNodes(
                            nodes.map((n) => (n.id === selectedNode.id ? pasted : n)),
                          );
                          setShowCopyMenu(false);
                        }}
                      >
                        {t.fxRack.pasteNodeHere(nodeLoc.name)}
                      </button>
                    )}
                    {otherRoutes.length > 0 && (
                      <>
                        <button
                          type="button"
                          className="copy-menu-item"
                          onClick={() => {
                            onCopySingleNodeTo(selectedNode, 'all');
                            setShowCopyMenu(false);
                          }}
                        >
                          {t.fxRack.applyNodeToAll(nodeLoc.shortName)}
                        </button>
                        {otherRoutes.map((opt) => (
                          <button
                            key={`node_to_${opt.id}`}
                            type="button"
                            className="copy-menu-item"
                            onClick={() => {
                              onCopySingleNodeTo(selectedNode, opt.id);
                              setShowCopyMenu(false);
                            }}
                          >
                            {t.fxRack.sendNodeTo(nodeLoc.shortName, opt.label)}
                          </button>
                        ))}
                      </>
                    )}
                  </>
                )}

                {otherRoutes.length > 0 && (
                  <>
                    <div className="sep-h" />
                    <div className="copy-section-label">{t.fxRack.copyChainFrom}</div>
                    {otherRoutes.map((opt) => (
                      <button
                        key={`from_${opt.id}`}
                        type="button"
                        className="copy-menu-item"
                        onClick={() => {
                          onCopyRouteScope(opt.id, activeRouteId, 'fx');
                          setShowCopyMenu(false);
                        }}
                      >
                        {t.fxRack.fromPrefix(opt.label)}
                      </button>
                    ))}

                    <div className="sep-h" />
                    <div className="copy-section-label">{t.fxRack.applyChainTo}</div>
                    <button
                      type="button"
                      className="copy-menu-item"
                      onClick={() => {
                        onCopyRouteScope(activeRouteId, 'all', 'fx');
                        setShowCopyMenu(false);
                      }}
                    >
                      {t.fxRack.applyChainToAll}
                    </button>
                    {otherRoutes.map((opt) => (
                      <button
                        key={`to_${opt.id}`}
                        type="button"
                        className="copy-menu-item"
                        onClick={() => {
                          onCopyRouteScope(activeRouteId, opt.id, 'fx');
                          setShowCopyMenu(false);
                        }}
                      >
                        {t.fxRack.toPrefix(opt.label)}
                      </button>
                    ))}
                  </>
                )}

                {otherRoutes.length === 0 && (
                  <div className="copy-hint">{t.fxRack.noOtherInputsHint}</div>
                )}
              </div>
            )}
          </div>

          <button
            type="button"
            className={`studio-pill-btn${!useFx ? ' active-bypass' : ''}`}
            onClick={onToggleGlobalBypass}
          >
            {t.fxRack.bypass}
          </button>
        </div>
      }
      onClose={onClose}
    >
      <div className="rack-layout">
        {/* Left sidebar FX node chain */}
        <aside className="rack-sidebar">
          <div className="rack-nodes-list">
            {nodes.map((node, idx) => {
              const nmLoc = t.fxRack.nodes[node.kind];
              const isSelected = selectedNode?.id === node.id;
              const live = nodeMeters[node.id];
              return (
                <div
                  key={node.id}
                  draggable
                  onDragStart={() => setDragIdx(idx)}
                  onDragOver={(e) => {
                    e.preventDefault();
                    if (dragOverIdx !== idx) setDragOverIdx(idx);
                  }}
                  onDrop={() => {
                    if (dragIdx !== null) reorderNodes(dragIdx, idx);
                    setDragIdx(null);
                    setDragOverIdx(null);
                  }}
                  onDragEnd={() => {
                    setDragIdx(null);
                    setDragOverIdx(null);
                  }}
                  className={`rack-node-item${isSelected ? ' selected' : ''}${node.bypass ? ' bypassed' : ''}${dragOverIdx === idx && dragIdx !== idx ? ' drag-over' : ''}`}
                  onClick={() => onSelectNode(node.id)}
                >
                  <span className="rack-grip" title={t.fxRack.dragToReorder}>
                    ≡
                  </span>
                  <div className="rack-node-name-wrap">
                    <span className="rack-node-name">{nmLoc.shortName}</span>
                    {live?.active && !node.bypass && <span className="node-active-dot" />}
                  </div>
                  <button
                    type="button"
                    className={`rack-byp-btn${node.bypass ? ' on' : ''}`}
                    onClick={(e) => {
                      e.stopPropagation();
                      updateNode(node.id, (n) => ({ ...n, bypass: !n.bypass }));
                    }}
                  >
                    {t.fxRack.bypShort}
                  </button>
                  <button
                    type="button"
                    className="rack-del-btn"
                    title={t.fxRack.removeNode}
                    onClick={(e) => {
                      e.stopPropagation();
                      removeNode(node.id);
                    }}
                  >
                    ×
                  </button>
                </div>
              );
            })}
          </div>

          <div className="rack-add-wrap">
            <button
              ref={addBtnRef}
              type="button"
              className={`rack-add-btn${showAddMenu ? ' open' : ''}`}
              onClick={() => setShowAddMenu((v) => !v)}
              aria-expanded={showAddMenu}
            >
              {t.fxRack.addNode}
            </button>
          </div>
        </aside>

        {showAddMenu && (
          <div className="dsp-picker-panel" ref={addPanelRef} role="dialog" aria-label="Add DSP Node">
            <div className="dsp-picker-header">
              <div className="dsp-picker-title-row">
                <span className="dsp-picker-title">ADD DSP NODE</span>
                <button
                  type="button"
                  className="dsp-picker-close"
                  onClick={() => setShowAddMenu(false)}
                  aria-label="Close"
                >
                  ×
                </button>
              </div>
              <div className="dsp-picker-search-wrap">
                <input
                  ref={dspSearchRef}
                  type="text"
                  className="dsp-picker-search"
                  value={dspSearch}
                  onChange={(e) => setDspSearch(e.target.value)}
                  placeholder="Search nodes... (e.g. chorus, wide, hiss)"
                />
                {dspSearch && (
                  <button
                    type="button"
                    className="dsp-picker-search-clear"
                    onClick={() => setDspSearch('')}
                    aria-label="Clear search"
                  >
                    ×
                  </button>
                )}
              </div>
            </div>

            <div className="dsp-picker-scroll">
              {filteredCatalogGroups.length === 0 ? (
                <div className="dsp-picker-empty">
                  No DSP nodes match &ldquo;{dspSearch}&rdquo;
                </div>
              ) : (
                filteredCatalogGroups.map((group) => (
                  <div key={group.id} className="dsp-picker-group">
                    <div className="dsp-picker-category">{group.label}</div>
                    <div className="dsp-picker-grid">
                      {group.items.map((item) => {
                        const loc = t.fxRack.nodes[item.kind];
                        const isActive = activeNodeKinds.has(item.kind);
                        return (
                          <button
                            key={item.kind}
                            type="button"
                            className={`dsp-node-card${isActive ? ' in-chain' : ''}`}
                            onClick={() => addNode(item.kind)}
                          >
                            <div className="dsp-node-card-top">
                              <span className="dsp-node-card-title">
                                {formatNodeCardTitle(loc.name)}
                              </span>
                            </div>
                            <div className="dsp-node-card-desc">{loc.description}</div>
                          </button>
                        );
                      })}
                    </div>
                  </div>
                ))
              )}
            </div>
          </div>
        )}

        {/* Right main node editor area */}
        <section className="rack-main">
          {selectedNode && meta && nodeLoc ? (
            <>
              <div className="rack-editor-scroll">
                <div className="rack-node-header">
                  <div>
                    <h2 className="rack-node-heading">{nodeLoc.name}</h2>
                    <div className="rack-node-desc">{nodeLoc.description}</div>
                  </div>
                  <div className="row" style={{ gap: 8, flexShrink: 0 }}>
                    <span className="latency-chip">
                      +{meta.dspLatencyMs.toFixed(1)} {t.fxRack.dspUnit}
                    </span>
                    {selectedNode.kind === 'transient' && (
                      <button
                        type="button"
                        className="studio-pill-btn"
                        onClick={() => setShowTransientDisplay((v) => !v)}
                      >
                        {showTransientDisplay ? `⌄ ${t.fxRack.display}` : `› ${t.fxRack.display}`}
                      </button>
                    )}
                  </div>
                </div>

                <div className="rack-divider" />

                {selectedNode.kind === 'eq' ? (
                  selectedNode.eq && (
                    <EqEditorPanel
                      eq={selectedNode.eq}
                      sampleRate={sampleRate}
                      copiedEq={copiedEq}
                      onCopyEq={onCopyEq}
                      onPasteEq={onPasteEq}
                      onChange={(eq) => setEq(selectedNode.id, eq)}
                    />
                  )
                ) : selectedNode.kind === 'transient' ? (
                  <div className="transient-layout">
                    {showTransientDisplay && (
                      <TransientViz
                        node={selectedNode}
                        meter={nodeMeters[selectedNode.id]}
                      />
                    )}
                    {(['beginner', 'intermediate', 'advanced'] as ParamTier[]).map((tier) =>
                      renderTierSection(
                        selectedNode,
                        tier,
                        meta.params.filter((p) => p.tier === tier),
                      ),
                    )}
                  </div>
                ) : (
                  <div className="node-split-grid">
                    <div className="node-params-col">
                      {(['beginner', 'intermediate', 'advanced'] as ParamTier[]).map((tier) =>
                        renderTierSection(
                          selectedNode,
                          tier,
                          meta.params.filter((p) => p.tier === tier),
                        ),
                      )}
                      <div className="node-latency-box">
                        <strong>{t.fxRack.latencyLabel}:</strong> {nodeLoc.latencyNote}
                      </div>
                    </div>

                    <div className="node-viz-col">
                      {selectedNode.kind === 'noise_suppression' && (
                        <NoiseSuppressionViz
                          node={selectedNode}
                          meter={nodeMeters[selectedNode.id]}
                          blockLatencyMs={blockLatencyMs}
                        />
                      )}
                      {selectedNode.kind === 'gain' && (
                        <GainViz
                          node={selectedNode}
                          meter={nodeMeters[selectedNode.id]}
                          onChangeParam={(k, v) => setParam(selectedNode.id, k, v)}
                        />
                      )}
                      {selectedNode.kind === 'de_esser' && (
                        <DeEsserViz
                          node={selectedNode}
                          meter={nodeMeters[selectedNode.id]}
                          onChangeParam={(k, v) => setParam(selectedNode.id, k, v)}
                        />
                      )}
                      {selectedNode.kind === 'compressor' && (
                        <CompressorViz
                          node={selectedNode}
                          meter={nodeMeters[selectedNode.id]}
                          onChangeParam={(k, v) => setParam(selectedNode.id, k, v)}
                        />
                      )}
                      {selectedNode.kind === 'limiter' && (
                        <LimiterViz
                          node={selectedNode}
                          meter={nodeMeters[selectedNode.id]}
                        />
                      )}
                      {selectedNode.kind === 'chorus' && (
                        <ChorusViz
                          node={selectedNode}
                          meter={nodeMeters[selectedNode.id]}
                        />
                      )}
                      {selectedNode.kind === 'flanger' && (
                        <FlangerViz
                          node={selectedNode}
                          meter={nodeMeters[selectedNode.id]}
                        />
                      )}
                      {selectedNode.kind === 'phaser' && (
                        <PhaserViz
                          node={selectedNode}
                          meter={nodeMeters[selectedNode.id]}
                        />
                      )}
                      {selectedNode.kind === 'stereo_imager' && (
                        <StereoImagerViz
                          node={selectedNode}
                          meter={nodeMeters[selectedNode.id]}
                        />
                      )}
                      {selectedNode.kind === 'widener' && (
                        <WidenerViz
                          node={selectedNode}
                          meter={nodeMeters[selectedNode.id]}
                        />
                      )}
                    </div>
                  </div>
                )}
              </div>

              {/* Bottom latency summary bar */}
              <div className="rack-footer">
                <span>
                  {t.fxRack.footerChainDelay}:{' '}
                  <strong className="mono-accent">{dspLatencyMs.toFixed(1)} ms</strong>{' '}
                  ({t.fxRack.footerZeroLookahead})
                </span>
                <span className="footer-dot">·</span>
                <span>
                  {t.fxRack.footerAudioBlock}: <strong>{blockLatencyMs.toFixed(1)} ms</strong> (
                  {t.fxRack.footerSamplesAt(512, (sampleRate / 1000).toFixed(1))})
                </span>
                <span className="footer-dot">·</span>
                <span>
                  {t.fxRack.footerEstTotal}: <strong>{estTotalLatencyMs.toFixed(1)} ms</strong>
                  {baseLatencyMs + outputLatencyMs > 0
                    ? ` ${t.fxRack.footerInclIo((baseLatencyMs + outputLatencyMs).toFixed(1))}`
                    : ` ${t.fxRack.footerDeviceDependent}`}
                </span>
              </div>
            </>
          ) : (
            <div className="empty-rack-msg">
              {t.fxRack.emptyRackBefore} <strong>{t.fxRack.addNode}</strong>{' '}
              {t.fxRack.emptyRackAfter}
            </div>
          )}
        </section>
      </div>
    </FloatingWindow>
  );
};
