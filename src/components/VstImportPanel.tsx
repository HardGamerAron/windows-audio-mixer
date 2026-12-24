import React, { useMemo, useRef, useState } from 'react';
import { useI18n } from '../i18n';
import { VstFormat, VstLibraryState, VstPluginEntry } from '../settings';

interface VstImportPanelProps {
  library: VstLibraryState;
  onChange: (next: VstLibraryState) => void;
}

type FormatFilter = 'ALL' | VstFormat;

function formatBytes(bytes: number): string {
  if (bytes <= 0) return '0 B';
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function detectPluginFormat(fileName: string): VstFormat | null {
  const lower = fileName.toLowerCase();
  if (lower.endsWith('.vst3')) return 'VST3';
  if (lower.endsWith('.dll')) return 'VST2';
  if (lower.endsWith('.js') || lower.endsWith('.wasm')) return 'Worklet';
  return null;
}

function cleanPluginName(fileName: string): string {
  return fileName.replace(/\.(vst3|dll|js|wasm)$/i, '');
}

export const VstImportPanel: React.FC<VstImportPanelProps> = ({ library, onChange }) => {
  const { t } = useI18n();
  const [newPath, setNewPath] = useState('');
  const [searchQuery, setSearchQuery] = useState('');
  const [formatFilter, setFormatFilter] = useState<FormatFilter>('ALL');
  const [dragActive, setDragActive] = useState(false);
  const [scanSummary, setScanSummary] = useState<string | null>(null);

  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const folderInputRef = useRef<HTMLInputElement | null>(null);

  const ingestFiles = (fileList: FileList | null, sourceLabel: string) => {
    if (!fileList || fileList.length === 0) return;
    const existingKeys = new Set(
      library.plugins.map((p) => `${p.format}:${p.path.toLowerCase()}`),
    );
    const added: VstPluginEntry[] = [];
    let skipped = 0;

    for (let i = 0; i < fileList.length; i++) {
      const f = fileList[i];
      const format = detectPluginFormat(f.name);
      if (!format) {
        skipped++;
        continue;
      }
      const relPath =
        (f as File & { webkitRelativePath?: string }).webkitRelativePath || f.name;
      const key = `${format}:${relPath.toLowerCase()}`;
      if (existingKeys.has(key)) continue;
      existingKeys.add(key);

      added.push({
        id: `vst_${Date.now().toString(36)}_${i}_${Math.random().toString(36).slice(2, 6)}`,
        name: cleanPluginName(f.name),
        fileName: f.name,
        format,
        path: relPath,
        sizeBytes: f.size,
        enabled: true,
        addedAt: Date.now(),
      });
    }

    if (added.length > 0) {
      onChange({
        ...library,
        plugins: [...added, ...library.plugins],
      });
      setScanSummary(t.vst.importedSummary(added.length, sourceLabel));
    } else if (skipped > 0) {
      setScanSummary(t.vst.noSupportedSummary(sourceLabel));
    } else {
      setScanSummary(t.vst.alreadyInLibSummary(sourceLabel));
    }
  };

  const addSearchPath = () => {
    const trimmed = newPath.trim();
    if (!trimmed) return;
    if (library.searchPaths.some((p) => p.toLowerCase() === trimmed.toLowerCase())) {
      setNewPath('');
      return;
    }
    onChange({
      ...library,
      searchPaths: [...library.searchPaths, trimmed],
    });
    setNewPath('');
  };

  const removeSearchPath = (idx: number) => {
    onChange({
      ...library,
      searchPaths: library.searchPaths.filter((_, i) => i !== idx),
    });
  };

  const togglePlugin = (id: string) => {
    onChange({
      ...library,
      plugins: library.plugins.map((p) => (p.id === id ? { ...p, enabled: !p.enabled } : p)),
    });
  };

  const removePlugin = (id: string) => {
    onChange({
      ...library,
      plugins: library.plugins.filter((p) => p.id !== id),
    });
  };

  const filteredPlugins = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return library.plugins.filter((p) => {
      if (formatFilter !== 'ALL' && p.format !== formatFilter) return false;
      if (!q) return true;
      return (
        p.name.toLowerCase().includes(q) ||
        p.path.toLowerCase().includes(q) ||
        p.format.toLowerCase().includes(q)
      );
    });
  }, [library.plugins, searchQuery, formatFilter]);

  const counts = useMemo(() => {
    let vst3 = 0;
    let vst2 = 0;
    let worklet = 0;
    for (const p of library.plugins) {
      if (p.format === 'VST3') vst3++;
      else if (p.format === 'VST2') vst2++;
      else worklet++;
    }
    return { vst3, vst2, worklet };
  }, [library.plugins]);

  return (
    <div className="settings-scroll">
      <div className="notice-banner" style={{ marginBottom: 12 }}>
        {t.vst.notice}
      </div>

      <div className="settings-grid">
        {/* Left Card: Scan Folders & File Import */}
        <section className="settings-card">
          <div className="settings-card-head">
            <h2 className="settings-card-title">{t.vst.importTitle}</h2>
            <span className="settings-card-sub">{t.vst.importSub}</span>
          </div>

          <div
            className={`vst-dropzone${dragActive ? ' active' : ''}`}
            onDragOver={(e) => {
              e.preventDefault();
              setDragActive(true);
            }}
            onDragLeave={() => setDragActive(false)}
            onDrop={(e) => {
              e.preventDefault();
              setDragActive(false);
              ingestFiles(e.dataTransfer.files, t.vst.sourceDrop);
            }}
          >
            <div className="settings-row-title">{t.vst.dropTitle}</div>
            <div className="settings-row-desc">{t.vst.dropDesc}</div>
            <div className="row-wrap" style={{ justifyContent: 'center', marginTop: 6 }}>
              <button
                type="button"
                className="btn primary"
                onClick={() => fileInputRef.current?.click()}
              >
                {t.vst.importFilesBtn}
              </button>
              <button
                type="button"
                className="btn"
                onClick={() => folderInputRef.current?.click()}
              >
                {t.vst.scanFolderBtn}
              </button>
            </div>
          </div>

          <input
            ref={fileInputRef}
            type="file"
            multiple
            accept=".vst3,.dll,.js,.wasm"
            style={{ display: 'none' }}
            onChange={(e) => {
              ingestFiles(e.target.files, t.vst.sourcePicker);
              e.target.value = '';
            }}
          />
          <input
            ref={folderInputRef}
            type="file"
            multiple
            webkitdirectory=""
            style={{ display: 'none' }}
            onChange={(e) => {
              ingestFiles(e.target.files, t.vst.sourceFolder);
              e.target.value = '';
            }}
          />

          {scanSummary && <div className="notice-banner">{scanSummary}</div>}

          <div className="settings-card-head" style={{ marginTop: 4 }}>
            <h3 className="settings-row-title" style={{ margin: 0 }}>
              {t.vst.searchPathsTitle}
            </h3>
            <span className="settings-card-sub">{t.vst.searchPathsSub}</span>
          </div>

          <div className="vst-paths-list">
            {library.searchPaths.map((path, idx) => (
              <div key={`${path}_${idx}`} className="vst-path-row">
                <span className="mono-sm truncate" title={path}>
                  {path}
                </span>
                <button
                  type="button"
                  className="win-icon-btn small close"
                  title={t.vst.removePathTip}
                  onClick={() => removeSearchPath(idx)}
                >
                  ×
                </button>
              </div>
            ))}
          </div>

          <div className="row" style={{ gap: 6 }}>
            <input
              type="text"
              className="settings-text-input"
              placeholder="C:\Program Files\Common Files\VST3"
              value={newPath}
              onChange={(e) => setNewPath(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === 'Enter') addSearchPath();
              }}
            />
            <button type="button" className="btn" onClick={addSearchPath}>
              {t.vst.addPathBtn}
            </button>
          </div>
        </section>

        {/* Right Card: Imported Plugin Library */}
        <section className="settings-card">
          <div className="settings-card-head">
            <div className="row" style={{ justifyContent: 'space-between' }}>
              <h2 className="settings-card-title">{t.vst.libraryTitle(library.plugins.length)}</h2>
              <div className="row" style={{ gap: 6 }}>
                <span className="strip-fx-badge">VST3: {counts.vst3}</span>
                <span className="strip-fx-badge">VST2: {counts.vst2}</span>
                {counts.worklet > 0 && (
                  <span className="strip-fx-badge">Web: {counts.worklet}</span>
                )}
              </div>
            </div>
            <span className="settings-card-sub">{t.vst.librarySub}</span>
          </div>

          <div className="row-wrap" style={{ gap: 6 }}>
            {(['ALL', 'VST3', 'VST2', 'Worklet'] as FormatFilter[]).map((fmt) => (
              <button
                key={fmt}
                type="button"
                className={`studio-pill-btn${formatFilter === fmt ? ' active' : ''}`}
                onClick={() => setFormatFilter(fmt)}
              >
                {fmt === 'ALL' ? t.vst.filterAll : fmt.toUpperCase()}
              </button>
            ))}

            <input
              type="text"
              className="settings-text-input"
              style={{ flex: 1, minWidth: 140 }}
              placeholder={t.vst.filterPlaceholder}
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
            />

            {library.plugins.length > 0 && (
              <button
                type="button"
                className="btn"
                onClick={() => {
                  onChange({ ...library, plugins: [] });
                  setScanSummary(t.vst.clearedSummary);
                }}
              >
                {t.vst.clearAllBtn}
              </button>
            )}
          </div>

          <div className="vst-plugin-list">
            {filteredPlugins.length === 0 ? (
              <div className="vst-empty">
                {library.plugins.length === 0 ? t.vst.emptyLibrary : t.vst.noMatch}
              </div>
            ) : (
              filteredPlugins.map((plugin) => (
                <div
                  key={plugin.id}
                  className={`vst-plugin-item${plugin.enabled ? '' : ' disabled'}`}
                >
                  <span className={`vst-fmt-badge ${plugin.format.toLowerCase()}`}>
                    {plugin.format}
                  </span>
                  <div className="vst-plugin-meta">
                    <span className="settings-row-title truncate">{plugin.name}</span>
                    <span className="mono-sm truncate" title={plugin.path}>
                      {plugin.path} · {formatBytes(plugin.sizeBytes)}
                    </span>
                  </div>
                  <button
                    type="button"
                    className={`studio-switch${plugin.enabled ? ' on' : ''}`}
                    title={plugin.enabled ? t.vst.pluginEnabledTip : t.vst.pluginBypassedTip}
                    onClick={() => togglePlugin(plugin.id)}
                    aria-pressed={plugin.enabled}
                  >
                    <span className="studio-switch-knob" />
                  </button>
                  <button
                    type="button"
                    className="win-icon-btn small close"
                    title={t.vst.removePluginTip}
                    onClick={() => removePlugin(plugin.id)}
                  >
                    ×
                  </button>
                </div>
              ))
            )}
          </div>
        </section>
      </div>
    </div>
  );
};
