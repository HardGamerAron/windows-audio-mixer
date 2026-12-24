import React from 'react';
import { getTranslations, TranslationDict, useI18n } from '../i18n';
import {
  APP_VERSION,
  AppSettings,
  GITHUB_REPO,
  UPDATE_SCHEDULE_OPTIONS,
  UpdateChannel,
  UpdateCheckSchedule,
} from '../settings';

export interface UpdateCheckResult {
  checkedAt: number;
  latestVersion: string;
  hasUpdate: boolean;
  notes: string;
  url: string;
  statusNote: string;
  failed?: boolean;
}

function normalizeSemver(v: string): [number, number, number] {
  const clean = v.trim().replace(/^v/i, '').split(/[-+]/)[0];
  const parts = clean.split('.').map((p) => parseInt(p, 10) || 0);
  return [parts[0] ?? 0, parts[1] ?? 0, parts[2] ?? 0];
}

export function compareSemver(a: string, b: string): number {
  const pa = normalizeSemver(a);
  const pb = normalizeSemver(b);
  for (let i = 0; i < 3; i++) {
    if (pa[i] > pb[i]) return 1;
    if (pa[i] < pb[i]) return -1;
  }
  return 0;
}

export async function performUpdateCheck(
  channel: UpdateChannel,
  t: TranslationDict = getTranslations('en'),
): Promise<UpdateCheckResult> {
  const checkedAt = Date.now();
  const repoUrl = `https://github.com/${GITHUB_REPO}`;
  const channelLabel = channel === 'prerelease' ? t.updates.prerelease : t.updates.stable;

  try {
    const res = await fetch(`https://api.github.com/repos/${GITHUB_REPO}/releases?per_page=8`, {
      headers: { Accept: 'application/vnd.github+json' },
    });

    if (res.ok) {
      const releases = (await res.json()) as Array<{
        tag_name?: string;
        name?: string;
        body?: string;
        html_url?: string;
        prerelease?: boolean;
        draft?: boolean;
      }>;
      const eligible = releases.filter(
        (r) => !r.draft && (channel === 'prerelease' || !r.prerelease),
      );
      if (eligible.length > 0) {
        const latest = eligible[0];
        const tag = (latest.tag_name || latest.name || APP_VERSION).replace(/^v/i, '');
        const hasUpdate = compareSemver(tag, APP_VERSION) > 0;
        return {
          checkedAt,
          latestVersion: tag,
          hasUpdate,
          notes:
            latest.body?.trim() ||
            t.updates.notesReleaseFound(channelLabel, tag, GITHUB_REPO),
          url: latest.html_url || `${repoUrl}/releases`,
          statusNote: hasUpdate
            ? t.updates.statusNewVersion(tag)
            : t.updates.statusLatest(APP_VERSION),
        };
      }
    }

    // Fallback to tags if no published GitHub releases exist yet
    const tagsRes = await fetch(`https://api.github.com/repos/${GITHUB_REPO}/tags?per_page=5`, {
      headers: { Accept: 'application/vnd.github+json' },
    });
    if (tagsRes.ok) {
      const tags = (await tagsRes.json()) as Array<{ name?: string }>;
      if (tags.length > 0 && tags[0].name) {
        const tag = tags[0].name.replace(/^v/i, '');
        const hasUpdate = compareSemver(tag, APP_VERSION) > 0;
        return {
          checkedAt,
          latestVersion: tag,
          hasUpdate,
          notes: t.updates.notesTagFound(tag),
          url: `${repoUrl}/tags`,
          statusNote: hasUpdate
            ? t.updates.statusNewTag(tag)
            : t.updates.statusLatest(APP_VERSION),
        };
      }
    }

    return {
      checkedAt,
      latestVersion: APP_VERSION,
      hasUpdate: false,
      notes: t.updates.notesNoReleases(APP_VERSION),
      url: `${repoUrl}/releases`,
      statusNote: t.updates.statusNoReleases(APP_VERSION),
    };
  } catch {
    return {
      checkedAt,
      latestVersion: APP_VERSION,
      hasUpdate: false,
      notes: t.updates.notesNetworkError,
      url: `${repoUrl}/releases`,
      statusNote: t.updates.statusFailed,
      failed: true,
    };
  }
}

function formatDateTime(ts: number | null, t: TranslationDict): string {
  if (!ts) return t.updates.neverChecked;
  try {
    return new Date(ts).toLocaleString(t.localeTag);
  } catch {
    return String(ts);
  }
}

function computeNextCheckLabel(settings: AppSettings, t: TranslationDict): string {
  if (settings.updateCheckSchedule === 'never') return t.updates.disabledManual;
  if (settings.updateCheckSchedule === 'startup') return t.updates.onNextStartup;
  const opt = UPDATE_SCHEDULE_OPTIONS.find((o) => o.id === settings.updateCheckSchedule);
  if (!opt || !opt.intervalMs) return t.updates.scheduled;
  if (!settings.lastUpdateCheckAt) return t.updates.dueImmediately;
  const nextAt = settings.lastUpdateCheckAt + opt.intervalMs;
  if (nextAt <= Date.now()) return t.updates.dueNow;
  return formatDateTime(nextAt, t);
}

interface UpdateCheckerPanelProps {
  settings: AppSettings;
  checking: boolean;
  statusMessage: string | null;
  onChangeSchedule: (schedule: UpdateCheckSchedule) => void;
  onChangeChannel: (channel: UpdateChannel) => void;
  onCheckNow: () => void;
  onClearHistory: () => void;
}

export const UpdateCheckerPanel: React.FC<UpdateCheckerPanelProps> = ({
  settings,
  checking,
  statusMessage,
  onChangeSchedule,
  onChangeChannel,
  onCheckNow,
  onClearHistory,
}) => {
  const { t } = useI18n();
  const hasRemoteVersion = Boolean(settings.lastUpdateVersion);
  const updateAvailable =
    hasRemoteVersion &&
    compareSemver(settings.lastUpdateVersion ?? APP_VERSION, APP_VERSION) > 0;

  return (
    <div className="settings-scroll">
      <div className="settings-grid">
        {/* Left Card: Schedule & Channel */}
        <section className="settings-card">
          <div className="settings-card-head">
            <h2 className="settings-card-title">{t.updates.scheduleTitle}</h2>
            <span className="settings-card-sub">{t.updates.scheduleSub}</span>
          </div>

          <div className="update-schedule-list">
            {UPDATE_SCHEDULE_OPTIONS.map((opt) => {
              const active = settings.updateCheckSchedule === opt.id;
              const loc = t.updates.schedules[opt.id];
              return (
                <button
                  key={opt.id}
                  type="button"
                  className={`schedule-option-card${active ? ' active' : ''}`}
                  onClick={() => onChangeSchedule(opt.id)}
                >
                  <div className="schedule-option-top">
                    <span className={`schedule-radio${active ? ' on' : ''}`} />
                    <span className="settings-row-title">{loc.label}</span>
                  </div>
                  <span className="settings-row-desc">{loc.description}</span>
                </button>
              );
            })}
          </div>

          <div className="settings-row" style={{ marginTop: 4 }}>
            <div className="settings-row-info">
              <span className="settings-row-title">{t.updates.channelTitle}</span>
              <span className="settings-row-desc">{t.updates.channelDesc}</span>
            </div>
            <div className="row" style={{ gap: 6 }}>
              <button
                type="button"
                className={`studio-pill-btn${settings.updateChannel === 'stable' ? ' active' : ''}`}
                onClick={() => onChangeChannel('stable')}
              >
                {t.updates.stable}
              </button>
              <button
                type="button"
                className={`studio-pill-btn${settings.updateChannel === 'prerelease' ? ' active' : ''}`}
                onClick={() => onChangeChannel('prerelease')}
              >
                {t.updates.prerelease}
              </button>
            </div>
          </div>
        </section>

        {/* Right Card: Version & Check Status */}
        <section className="settings-card">
          <div className="settings-card-head">
            <div className="row" style={{ justifyContent: 'space-between' }}>
              <h2 className="settings-card-title">{t.updates.checkerTitle}</h2>
              <span className={`strip-fx-badge${updateAvailable ? ' amber' : ''}`}>
                {checking
                  ? t.updates.checkingBadge
                  : updateAvailable
                    ? t.updates.availableBadge(settings.lastUpdateVersion ?? '')
                    : settings.lastUpdateCheckAt
                      ? t.updates.upToDateBadge
                      : `v${APP_VERSION}`}
              </span>
            </div>
            <span className="settings-card-sub">
              {t.updates.repositoryLabel}: <span className="mono-sm">{GITHUB_REPO}</span>
            </span>
          </div>

          <div className="update-meta-grid">
            <div className="update-meta-box">
              <span className="info-label">{t.updates.installedVersion}</span>
              <span className="mono-accent">v{APP_VERSION}</span>
            </div>
            <div className="update-meta-box">
              <span className="info-label">{t.updates.latestFound}</span>
              <span className="mono">
                {settings.lastUpdateVersion ? `v${settings.lastUpdateVersion}` : '—'}
              </span>
            </div>
            <div className="update-meta-box">
              <span className="info-label">{t.updates.lastChecked}</span>
              <span className="mono-sm">{formatDateTime(settings.lastUpdateCheckAt, t)}</span>
            </div>
            <div className="update-meta-box">
              <span className="info-label">{t.updates.nextScheduled}</span>
              <span className="mono-sm">{computeNextCheckLabel(settings, t)}</span>
            </div>
          </div>

          <div className="row-wrap" style={{ gap: 8 }}>
            <button
              type="button"
              className="btn primary"
              disabled={checking}
              onClick={onCheckNow}
            >
              {checking ? t.updates.checkingBtn : t.updates.checkNowBtn}
            </button>

            {settings.lastUpdateCheckAt !== null && (
              <button type="button" className="btn" onClick={onClearHistory}>
                {t.updates.clearHistoryBtn}
              </button>
            )}

            {settings.lastUpdateUrl && (
              <a
                className="btn"
                href={settings.lastUpdateUrl}
                target="_blank"
                rel="noopener noreferrer"
                style={{ textDecoration: 'none' }}
              >
                {t.updates.viewReleasesBtn}
              </a>
            )}
          </div>

          {statusMessage && <div className="notice-banner">{statusMessage}</div>}

          <div className="update-notes-box">
            <div className="info-label" style={{ marginBottom: 6 }}>
              {t.updates.releaseNotesHeader}
            </div>
            <div className="update-notes-text">
              {settings.lastUpdateNotes || t.updates.defaultNotes(APP_VERSION)}
            </div>
          </div>
        </section>
      </div>
    </div>
  );
};
