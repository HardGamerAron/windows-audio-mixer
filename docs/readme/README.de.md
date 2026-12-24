<div align="center">

# Windows Audio Mixer

**Adaptiver Milchglas-Audiomixer mit niedriger Latenz, kanalbezogenem FX-Rack, parametrischem EQ und Echtzeit-Web-Audio-Routing.**

[English](../../README.md) · [Français](README.fr.md) · [Español](README.es.md) · [Magyar](README.hu.md) · **Deutsch** · [简体中文](README.zh.md) · [日本語](README.ja.md)

![React](https://img.shields.io/badge/React-19-64748b?style=flat-square&logo=react&logoColor=white)
![TypeScript](https://img.shields.io/badge/TypeScript-5.7-475569?style=flat-square&logo=typescript&logoColor=white)
![Vite](https://img.shields.io/badge/Vite-6-334155?style=flat-square&logo=vite&logoColor=white)
![Sprachen](https://img.shields.io/badge/i18n-7_Sprachen-6488b5?style=flat-square)
![Lizenz](https://img.shields.io/badge/Lizenz-MIT-4d9b7c?style=flat-square)

</div>

---

## Überblick

Windows Audio Mixer ist ein schlankes, übersichtliches Audio-Routing-Pult mit einer **adaptiven Milchglas-Oberfläche**, die sich automatisch an dein helles oder dunkles Systemdesign und optionale Akzentfarben anpasst. Erstelle und lösche Eingänge und Ausgangsbusse flexibel, bearbeite jeden Kanal mit einem **7-stufigen Echtzeit-FX-Rack** und **parametrischem Mehrband-EQ**, überwache die **HW- und BUS-Latenz** live und wechsle sofort zwischen **7 Sprachen**.

---

## Signalarchitektur

```text
┌───────────────────┐     ┌────────────────────────────────────────────────┐     ┌────────────────────┐
│  Eingangsquellen  │ ──▶ │             FX-Rack je Kanal                   │ ──▶ │   Ausgangsbusse    │
│  Mic / Line / Aux │     │  Rauschunt. → Gain → De-Esser → Comp → Limiter │     │  Master / Monitor  │
│ Erstellen/Löschen │     │      → Transient-Shaper → Parametrischer EQ    │     │ Umbenennen·Routen  │
└───────────────────┘     └────────────────────────────────────────────────┘     └────────────────────┘
                                              │
                              ┌───────────────┴───────────────┐
                              ▼                               ▼
                    Echtzeit-Telemetrie              Tray-Dock
                   HW- / BUS-Pfadlatenz        Schnell-Stumm & Öffnen
```

---

## Hauptfunktionen

### Mischung & Routing
- **Dynamische Eingänge & Ausgänge** — Erstelle, lösche, benenne um und route Eingänge sowie Ausgangsbusse direkt im Haupt-Rack.
- **Präzise Kanalzüge** — Flüssige, GPU-beschleunigte dB-Meter mit optionalem Peak-Hold, Mausrad-Steuerung und Doppelklick-Reset (`0 dB` / `100 %`).
- **Deutlicher Stummschalt-Status** — Bei aktiviertem **M / Stumm** leuchtet die Taste rot, während der restliche Kanalzug dezent abgedunkelt und entsättigt wird.
- **Einstellungen kopieren & einfügen** — Übertrage ganze FX-Ketten, EQ-Kurven oder Kanaleinstellungen mit einem Klick auf andere Eingänge oder Busse.
- **Systemlautstärken** — Eigene Regler für Gesamtlautstärke und Mikrofon mit Pegelanzeige und Direkt-Stummschaltung.

### Echtzeit-FX-Rack & parametrischer EQ
- **Frei bewegliche Fenster** — FX-Rack und Ausgangs-EQ lassen sich mit 8-Wege-Griffen frei verschieben und skalieren.
- **7 integrierte DSP-Module** — Gegliedert in Einsteiger, Fortgeschritten und Experte:

| Effekt | Kernfunktionen |
| :--- | :--- |
| **Rauschunterdrückung** | Adaptive Gate- und Störgeräuschfilterung mit Live-Ansicht |
| **Gain & Pan** | Pegelanpassung, Stereo-Balance und Phasenumkehr |
| **De-Esser** | Erkennung und Dämpfung von Zischlauten mit Listen- und Delta-Modus |
| **Kompressor** | Threshold, Ratio, Attack, Release, Knee und Gain-Reduction-Meter |
| **Limiter** | Spitzenwertbegrenzung mit schneller Release-Regelung |
| **Transient-Shaper** | Formung von Attack und Sustain mit Echtzeit-Hüllkurve |
| **Parametrischer EQ** | Mehrband-Biquad-EQ (`Peak`, `Low Shelf`, `High Shelf`, `Low Pass`, `High Pass`, `Notch`) mit interaktiver Kurve |

### Adaptive Milchglas-Oberfläche
- **Auto / Dunkel / Hell** — Entsättigtes transluzentes Glas mit einstellbarer Deckkraft, Unschärfe und Farbtönung.
- **Einheitliche Bedienelemente** — Auf das Theme abgestimmte Buttons, Dropdowns mit adaptiven Pfeilen, gefüllte horizontale/vertikale Schieberegler und schlanke Scrollbars ohne Pfeiltasten.
- **5 integrierte UI/UX-Presets** — `Studio Glass`, `Minimal Overlay`, `Deep Slate`, `Daylight Frost` und `Compact Streamer`.
- **Oberflächen-Zoom** — Skaliere den gesamten Arbeitsbereich von `75 %` bis `135 %` (Doppelklick setzt auf `100 %` zurück).

### Latenz-Telemetrie & Workflow
- **Live-Latenzleiste** — Klicke oben auf **HW** oder **BUS** für die genaue Aufschlüsselung nach Engine-Puffer, Effekt-DSP, Treiber und Geräten.
- **Hotkeys & Medientasten** — Belege Tastenkürzel und Hardware-Medientasten (Wiedergabe/Pause, Stopp, Stumm/Lauter/Leiser) über die Media Session API.
- **Autostart & Tray-Dock** — Konfiguriere automatischen Engine-Start, Startverzögerung, Minimieren ins Tray über `×` und das kompakte schwebende Dock.
- **Einstellungszentrale** — Mit scrollbarer Untertab-Leiste:
  - **Allgemein** — Sprachauswahl, Autostart & Tray, UI-Presets, Zoom, Hotkeys und Layout-Optionen.
  - **VST2 / VST3 Plugins** — Suchpfade, Drag-and-Drop-Import, Formatfilter und individuelles Aktivieren/Deaktivieren.
  - **Updates** — Stable-/Vorab-Kanal, manuelle Prüfung, Änderungsprotokoll und Zeitplan (`Bei jedem Start`, `Täglich`, `Wöchentlich`, `Monatlich`, `Nie`).
  - **Lizenz** — Vollständige MIT-Lizenz mit Zwischenablage-Kopie und Zeitstempel der Zustimmung.

### Mehrsprachigkeit (7 Sprachen)
Wechsle die Sprache live unter **Einstellungen → Allgemein** über die scrollbare Auswahlliste — deine Einstellung bleibt gespeichert:

`EN` English · `FR` Français · `ES` Español · `HU` Magyar · `DE` Deutsch · `ZH` 简体中文 · `JA` 日本語

---

## Schnellstart

```bash
# Abhängigkeiten installieren
npm install

# Entwicklungsserver auf Port 3000 starten
npm run dev

# Typprüfung und Produktions-Build
npm run lint
npm run build

# Produktions-Build testen
npm run preview
```

---

## Projektstruktur

```text
src/
├── audio/           # Web-Audio-Engine, DSP-Helfer, FX-Knoten, parametrische EQ-Mathematik
├── components/      # FX-Rack, EQ-Editor, Visualizer, Regler, VST, Updates, Lizenz, Latenzleiste
├── i18n/            # Übersetzungskontext, Schema und 7 Sprachdateien
├── App.tsx          # Hauptmixer, Systemlautstärken, Einstellungen und Tray-Dock
├── hotkeys.ts       # Tastenkürzel und Medientasten-Presets
├── settings.ts      # Gespeicherte Einstellungen, UI-Presets und Update-Zeitpläne
├── styles.css       # Adaptives Milchglas-Theme, eigene Regler, Buttons und Scrollbars
└── theme.ts         # Dynamischer CSS-Token-Generator für Dunkel- und Hellmodus
```

---

## Dokumentation

- [Architektur](../ARCHITECTURE.md)
- [Dateistruktur](../FILE_STRUCTURE.md)
- [Build-Phasen](../BUILD_PHASES.md)

---

## Lizenz

Veröffentlicht unter der [MIT-Lizenz](../../LICENSE).
