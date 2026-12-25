import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';

const PORT = Number(process.env.PORT) || 3000;
const ROOT = process.cwd();

const HTML = `<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>Windows Audio Mixer</title>
  <meta name="description" content="Low-memory native Rust studio audio mixer built with eframe/egui and cpal." />
  <meta property="og:title" content="Windows Audio Mixer" />
  <meta property="og:description" content="Low-memory native Rust studio audio mixer built with eframe/egui and cpal." />
  <style>
    :root { color-scheme: dark; }
    * { box-sizing: border-box; }
    body {
      margin: 0;
      min-height: 100vh;
      display: grid;
      place-items: center;
      padding: 24px;
      background: #0b0d10;
      color: #f4f6fa;
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
    }
    .card {
      width: min(720px, 100%);
      background: #13151a;
      border: 1px solid rgba(255,255,255,0.1);
      border-radius: 14px;
      padding: 28px;
      box-shadow: 0 20px 60px rgba(0,0,0,0.45);
    }
    .row { display: flex; align-items: center; gap: 12px; margin-bottom: 10px; }
    .dot { width: 10px; height: 10px; border-radius: 50%; background: #2ee6a6; box-shadow: 0 0 12px rgba(46,230,166,0.7); }
    h1 { margin: 0; font-size: 20px; letter-spacing: -0.01em; }
    p { margin: 10px 0; color: #a1a9b8; font-size: 14px; line-height: 1.55; }
    .code {
      margin: 14px 0;
      padding: 12px 14px;
      background: #0b0d10;
      border: 1px solid rgba(255,255,255,0.08);
      border-radius: 8px;
      font-family: ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;
      font-size: 13px;
      color: #2ee6a6;
      overflow-x: auto;
    }
    .grid {
      margin-top: 16px;
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(190px, 1fr));
      gap: 10px;
    }
    .item {
      background: #0f1116;
      border: 1px solid rgba(255,255,255,0.08);
      border-radius: 8px;
      padding: 10px 12px;
      font-size: 12.5px;
    }
    .item strong { display: block; color: #e2e8f0; margin-bottom: 3px; font-family: ui-monospace, monospace; }
    .item span { color: #8e96a3; }
    .note {
      margin-top: 18px;
      padding-top: 14px;
      border-top: 1px solid rgba(255,255,255,0.08);
      font-size: 12.5px;
      color: #8e96a3;
    }
  </style>
</head>
<body>
  <main class="card">
    <div class="row">
      <img src="/assets/icon.png" alt="" width="28" height="28" style="border-radius:6px" onerror="this.style.display='none'" />
      <h1>Windows Audio Mixer</h1>
      <span class="dot" aria-hidden="true"></span>
    </div>
    <p>This repository has been converted to the pure native <strong>Rust</strong> edition (<code>eframe</code>/<code>egui</code> + <code>cpal</code>/WASAPI). All previous React, Vite, and Tauri/WebView2 files have been removed.</p>
    <div class="code">cargo build --release &amp;&amp; .\\target\\release\\windows-audio-mixer.exe</div>
    <div class="grid">
      <div class="item"><strong>Cargo.toml</strong><span>eframe 0.31 · cpal 0.15 · serde</span></div>
      <div class="item"><strong>src/app.rs</strong><span>3-column resizable console &amp; dividers</span></div>
      <div class="item"><strong>src/ui_widgets.rs</strong><span>Studio faders, pills &amp; interactive EQ</span></div>
      <div class="item"><strong>src/audio.rs</strong><span>Real-time WASAPI audio engine</span></div>
      <div class="item"><strong>src/dsp.rs</strong><span>RBJ biquad EQ, gate, comp &amp; rings</span></div>
      <div class="item"><strong>src/model.rs</strong><span>Routing, themes &amp; config persistence</span></div>
    </div>
    <p class="note">Preview host has no Rust toolchain installed, so this lightweight page keeps the workspace preview running while you build natively on Windows or via the <strong>Build Windows Executable</strong> GitHub Actions workflow.</p>
  </main>
</body>
</html>`;

const server = http.createServer((req, res) => {
  const urlPath = (req.url || '/').split('?')[0];
  if (urlPath === '/assets/icon.png') {
    const iconPath = path.join(ROOT, 'assets', 'icon.png');
    if (fs.existsSync(iconPath)) {
      res.writeHead(200, { 'Content-Type': 'image/png', 'Cache-Control': 'max-age=3600' });
      fs.createReadStream(iconPath).pipe(res);
      return;
    }
  }
  res.writeHead(200, { 'Content-Type': 'text/html; charset=utf-8' });
  res.end(HTML);
});

server.listen(PORT, '0.0.0.0', () => {
  console.log(`Windows Audio Mixer (Rust repo preview) listening on http://localhost:${PORT}`);
});
