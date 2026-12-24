import React, { useState } from 'react';
import { useI18n } from '../i18n';
import { APP_VERSION, GITHUB_REPO } from '../settings';

const MIT_LICENSE_TEXT = `MIT License

Copyright (c) 2026 Audio Mixer Contributors

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.`;

interface LicensePanelProps {
  acceptedAt: number | null;
  onToggleAccept: (accepted: boolean) => void;
}

export const LicensePanel: React.FC<LicensePanelProps> = ({ acceptedAt, onToggleAccept }) => {
  const { t } = useI18n();
  const [copied, setCopied] = useState(false);

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(MIT_LICENSE_TEXT);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 1800);
    } catch {
      setCopied(false);
    }
  };

  return (
    <div className="settings-scroll">
      <div className="settings-grid">
        {/* Main License Document Card */}
        <section className="settings-card settings-card-wide">
          <div className="settings-card-head">
            <div className="row" style={{ justifyContent: 'space-between', flexWrap: 'wrap', gap: 8 }}>
              <div>
                <h2 className="settings-card-title">{t.license.title}</h2>
                <span className="settings-card-sub">
                  {t.license.subtitle(APP_VERSION, GITHUB_REPO)}
                </span>
              </div>
              <div className="row" style={{ gap: 8 }}>
                <span className="strip-fx-badge">{t.license.badge}</span>
                <button type="button" className="btn" onClick={() => void handleCopy()}>
                  {copied ? t.license.copiedBtn : t.license.copyBtn}
                </button>
              </div>
            </div>
          </div>

          <pre className="license-text-box">{MIT_LICENSE_TEXT}</pre>

          <div className="license-summary-grid">
            <div className="license-pill-card">
              <span className="info-label">{t.license.permissions}</span>
              <span className="settings-row-desc">{t.license.permissionsDesc}</span>
            </div>
            <div className="license-pill-card">
              <span className="info-label">{t.license.conditions}</span>
              <span className="settings-row-desc">{t.license.conditionsDesc}</span>
            </div>
            <div className="license-pill-card">
              <span className="info-label">{t.license.limitations}</span>
              <span className="settings-row-desc">{t.license.limitationsDesc}</span>
            </div>
          </div>

          <div className="settings-row" style={{ paddingTop: 4 }}>
            <div className="settings-row-info">
              <span className="settings-row-title">{t.license.ackTitle}</span>
              <span className="settings-row-desc">
                {acceptedAt
                  ? t.license.acceptedOn(new Date(acceptedAt).toLocaleString(t.localeTag))
                  : t.license.ackPrompt}
              </span>
            </div>
            <button
              type="button"
              className={`btn${acceptedAt ? ' primary' : ''}`}
              onClick={() => onToggleAccept(!acceptedAt)}
            >
              {acceptedAt ? t.license.acceptedBtn : t.license.acceptBtn}
            </button>
          </div>
        </section>
      </div>
    </div>
  );
};
