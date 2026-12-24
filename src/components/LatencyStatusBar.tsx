import React, { useEffect, useMemo, useRef, useState } from 'react';
import { EngineStatus, Route } from '../audio/audioEngine';
import { computeChainDspLatencyMs, FX_NODE_META } from '../audio/fx';
import { translateDeviceLabel, useI18n } from '../i18n';

interface LatencyStatusBarProps {
  running: boolean;
  startingCountdown: number | null;
  status: EngineStatus;
  routes: Route[];
  usedBuses: Array<{ id: string; label: string }>;
  onToggleEngine?: () => void;
}

type ActiveLatencyPopover = 'hw' | 'bus' | null;

function computePotentialChainDspMs(route: Route): number {
  let total = 0;
  for (const n of route.fxNodes) {
    total += FX_NODE_META[n.kind].dspLatencyMs;
  }
  return total;
}

export const LatencyStatusBar: React.FC<LatencyStatusBarProps> = ({
  running,
  startingCountdown,
  status,
  routes,
  usedBuses,
  onToggleEngine,
}) => {
  const { t } = useI18n();
  const [openPopover, setOpenPopover] = useState<ActiveLatencyPopover>(null);
  const wrapRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!openPopover) return;
    const onPointerDown = (e: PointerEvent) => {
      if (wrapRef.current && !wrapRef.current.contains(e.target as Node)) {
        setOpenPopover(null);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        setOpenPopover(null);
      }
    };
    window.addEventListener('pointerdown', onPointerDown);
    window.addEventListener('keydown', onKeyDown);
    return () => {
      window.removeEventListener('pointerdown', onPointerDown);
      window.removeEventListener('keydown', onKeyDown);
    };
  }, [openPopover]);

  const metrics = useMemo(() => {
    const engineMs = status.blockLatencyMs;
    const hwIoMs = status.baseLatencyMs + status.outputLatencyMs;
    const hwTotalMs = engineMs + hwIoMs;

    const routeDetails = routes.map((r, idx) => {
      const fxMs = computeChainDspLatencyMs(r.fxNodes, r.useFx);
      const potentialFxMs = computePotentialChainDspMs(r);
      const rawLabel = r.inputLabel ? translateDeviceLabel(r.inputLabel, t) : t.mixer.inputTitle(idx + 1);
      return {
        id: r.id,
        label: rawLabel,
        shortTag: t.mixer.inShort(idx + 1),
        outputId: r.outputId,
        fxMs,
        potentialFxMs,
        totalMs: hwTotalMs + fxMs,
      };
    });

    const maxFxMs = routeDetails.reduce((m, r) => Math.max(m, r.fxMs), 0);
    const maxPotentialFxMs = routeDetails.reduce((m, r) => Math.max(m, r.potentialFxMs), 0);
    const busMaxTotalMs = hwTotalMs + maxFxMs;

    const busDetails = usedBuses.map((bus) => {
      const feeding = routeDetails.filter((r) => r.outputId === bus.id);
      const maxFeedingFx = feeding.reduce((m, r) => Math.max(m, r.fxMs), 0);
      return {
        id: bus.id,
        label: translateDeviceLabel(bus.label, t),
        hwMs: hwTotalMs + maxFeedingFx,
      };
    });

    return {
      engineMs,
      hwIoMs,
      hwTotalMs,
      maxFxMs,
      maxPotentialFxMs,
      busMaxTotalMs,
      routeDetails,
      busDetails,
    };
  }, [status.blockLatencyMs, status.baseLatencyMs, status.outputLatencyMs, routes, usedBuses, t]);

  const srText =
    status.sampleRate % 1000 === 0
      ? `${status.sampleRate / 1000} KHZ`
      : `${(status.sampleRate / 1000).toFixed(1)} KHZ`;

  const statusLabel =
    startingCountdown !== null
      ? `${t.latencyBar.starting} (${startingCountdown}S)`
      : running
        ? t.latencyBar.online
        : t.latencyBar.offline;

  return (
    <div className="latency-status-bar" ref={wrapRef}>
      <span className="latency-bar-item mono-sm">{srText}</span>
      <span className="latency-sep">·</span>

      <button
        type="button"
        className={`latency-trigger${openPopover === 'hw' ? ' active' : ''}`}
        onClick={() => setOpenPopover((p) => (p === 'hw' ? null : 'hw'))}
        title={t.latencyBar.hwTitleAttr}
      >
        {t.latencyBar.hwBtn} {metrics.hwTotalMs.toFixed(1)} MS
      </button>

      <span className="latency-sep">·</span>

      <button
        type="button"
        className={`latency-trigger${openPopover === 'bus' ? ' active' : ''}`}
        onClick={() => setOpenPopover((p) => (p === 'bus' ? null : 'bus'))}
        title={t.latencyBar.busTitleAttr}
      >
        {t.latencyBar.busBtn} {metrics.busMaxTotalMs.toFixed(1)} MS
      </button>

      <span className="latency-sep">·</span>

      <button
        type="button"
        className={`latency-online-pill${running ? ' online' : startingCountdown !== null ? ' starting' : ''}`}
        onClick={onToggleEngine}
        title={running ? t.latencyBar.onlineTip : t.latencyBar.offlineTip}
      >
        <span
          className={`status-dot${running ? ' accent' : startingCountdown !== null ? ' amber' : ''}`}
        />
        <span>{statusLabel}</span>
      </button>

      {/* HW Path Latency Popover */}
      {openPopover === 'hw' && (
        <div className="latency-popover hw">
          <div className="latency-pop-title">{t.latencyBar.hwPopTitle}</div>

          <div className="latency-pop-rows">
            <div className="latency-pop-row total">
              <span>{t.latencyBar.total}</span>
              <span>{metrics.hwTotalMs.toFixed(1)} MS</span>
            </div>
            <div className="latency-pop-row">
              <span>{t.latencyBar.mixerEngine}</span>
              <span>{metrics.engineMs.toFixed(1)} MS</span>
            </div>
            <div className="latency-pop-row">
              <span>{t.latencyBar.audioIoHw}</span>
              <span>{metrics.hwIoMs.toFixed(1)} MS</span>
            </div>
          </div>

          {metrics.busDetails.length > 0 && (
            <>
              <div className="sep-h" />
              <div className="latency-pop-rows">
                {metrics.busDetails.map((b) => (
                  <div key={b.id} className="latency-pop-row">
                    <span className="truncate" title={b.label}>
                      {b.label.toUpperCase()}
                    </span>
                    <span>{b.hwMs.toFixed(1)} MS</span>
                  </div>
                ))}
              </div>
            </>
          )}

          <div className="sep-h" />
          <p className="latency-pop-desc">
            {t.latencyBar.hwPopDesc(status.blockSize, metrics.maxFxMs.toFixed(1))}
          </p>
        </div>
      )}

      {/* Bus Path Latency Popover */}
      {openPopover === 'bus' && (
        <div className="latency-popover bus">
          <div className="latency-pop-title">{t.latencyBar.busPopTitle}</div>

          <div className="latency-pop-rows">
            <div className="latency-pop-row total">
              <span>{t.latencyBar.total}</span>
              <span>{metrics.busMaxTotalMs.toFixed(1)} MS</span>
            </div>
            <div className="latency-pop-row">
              <span>{t.latencyBar.mixerEngine}</span>
              <span>{metrics.engineMs.toFixed(1)} MS</span>
            </div>
            <div className="latency-pop-row">
              <span>{t.latencyBar.yourEffects}</span>
              <span>{metrics.maxFxMs.toFixed(1)} MS</span>
            </div>
            {metrics.maxPotentialFxMs > metrics.maxFxMs && (
              <div className="latency-pop-row">
                <span>{t.latencyBar.potentialWithBypassed}</span>
                <span>{metrics.maxPotentialFxMs.toFixed(1)} MS</span>
              </div>
            )}
            <div className="latency-pop-row">
              <span>{t.latencyBar.audioDriverOutput}</span>
              <span>{metrics.hwIoMs.toFixed(1)} MS</span>
            </div>
            <div className="latency-pop-row">
              <span>{t.latencyBar.downstreamApp}</span>
              <span>0.0 MS</span>
            </div>
          </div>

          {metrics.routeDetails.length > 0 && (
            <>
              <div className="sep-h" />
              <div className="latency-pop-rows">
                {metrics.routeDetails.map((r) => (
                  <div key={r.id} className="latency-pop-row">
                    <span className="truncate" title={`${r.shortTag}: ${r.label}`}>
                      {r.shortTag} · {r.label.toUpperCase()}
                    </span>
                    <span>{r.totalMs.toFixed(1)} MS</span>
                  </div>
                ))}
              </div>
            </>
          )}

          <div className="sep-h" />
          <p className="latency-pop-desc">{t.latencyBar.busPopDesc}</p>
        </div>
      )}
    </div>
  );
};
