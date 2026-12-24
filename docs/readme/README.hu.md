<div align="center">

# Windows Audio Mixer

**Adaptív mattüveg megjelenésű, alacsony késleltetésű hangkeverő csatornánkénti FX rackkel, parametrikus EQ-val és valós idejű Web Audio útválasztással.**

[English](../../README.md) · [Français](README.fr.md) · [Español](README.es.md) · **Magyar** · [Deutsch](README.de.md) · [简体中文](README.zh.md) · [日本語](README.ja.md)

![React](https://img.shields.io/badge/React-19-64748b?style=flat-square&logo=react&logoColor=white)
![TypeScript](https://img.shields.io/badge/TypeScript-5.7-475569?style=flat-square&logo=typescript&logoColor=white)
![Vite](https://img.shields.io/badge/Vite-6-334155?style=flat-square&logo=vite&logoColor=white)
![Nyelvek](https://img.shields.io/badge/i18n-7_Nyelv-6488b5?style=flat-square)
![Licenc](https://img.shields.io/badge/Licenc-MIT-4d9b7c?style=flat-square)

</div>

---

## Áttekintés

A Windows Audio Mixer egy letisztult, gyors hangútválasztó keverőpult, amely **adaptív mattüveg felületével** automatikusan igazodik a rendszer világos/sötét témájához és az egyedi árnyalatokhoz. Szabadon hozhatsz létre és törölhetsz bemeneti csatornákat és kimeneti buszokat, minden csatornát egy **7 modulos valós idejű FX rackkel** és **többsávos parametrikus EQ-val** formálhatsz, élőben követheted a **HW és BUS késleltetést**, és azonnal válthatsz **7 nyelv** között.

---

## Jelút-architektúra

```text
┌───────────────────┐     ┌────────────────────────────────────────────────┐     ┌────────────────────┐
│  Bemeneti forrás  │ ──▶ │           Csatornánkénti FX Rack               │ ──▶ │   Kimeneti buszok  │
│  Mikrofon / Vonal │     │  Zajcsökk. → Gain → De-Esser → Comp → Limiter  │     │  Master / Monitor  │
│  Létrehoz & töröl │     │      → Tranziensformáló → Parametrikus EQ      │     │ Átnevez · Irányít  │
└───────────────────┘     └────────────────────────────────────────────────┘     └────────────────────┘
                                              │
                              ┌───────────────┴───────────────┐
                              ▼                               ▼
                   Valós idejű telemetria           Tálca dokk
                  HW / BUS késleltetés élőben    Gyors némítás & visszaállít
```

---

## Fő funkciók

### Keverés és útválasztás
- **Dinamikus bemenetek és kimenetek** — Hozz létre, törölj, nevezz át és irányíts át bemeneti csatornákat és kimeneti buszokat közvetlenül a fő rackből.
- **Kézreálló csatornasávok** — GPU-gyorsított dB-mérők választható csúcstartással, görgős állítással és duplakattos alaphelyzettel (`0 dB` / `100%`).
- **Egyértelmű némításjelzés** — Az **M / Némítás** gomb bekapcsolásakor vörösen izzik, miközben a csatorna többi része enyhén elszürkül és halványul, így rögtön látható, mi van elnémítva.
- **Beállítások másolása és beillesztése** — Egyetlen kattintással átemelhetsz teljes FX-láncot, EQ-görbét vagy csatornabeállítást más bemenetekre és kimeneti buszokra.
- **Rendszerhangerők fül** — Külön Fő hangerő és Mikrofon csatorna csúcsmérővel és gyors némítással.

### Valós idejű FX Rack és parametrikus EQ
- **Lebegő, átméretezhető ablakok** — Az FX Rack és a kimeneti EQ szerkesztő 8 irányban méretezhető és szabadon mozgatható.
- **7 beépített DSP modul** — Kezdő, Középhaladó és Haladó paraméterszintekre bontva:

| Effekt | Fő képességek |
| :--- | :--- |
| **Zajcsökkentő** | Adaptív zajkapu és mély moraj szűrés élő vizualizálóval |
| **Gain & Pan** | Jelszint, sztereó egyensúly és fázisfordítás |
| **De-Esser** | Sziszegés érzékelése és csökkentése figyelő és delta módokkal |
| **Kompresszor** | Küszöbszint, arány, attack, release, knee és erősítéscsökkentés-mérő |
| **Limiter** | Csúcsérték-védelem és gyors visszaállási idő |
| **Tranziensformáló** | Attack és sustain alakítás valós idejű burkológörbe-nézettel |
| **Parametrikus EQ** | Többsávos biquad EQ (`Peak`, `Low Shelf`, `High Shelf`, `Low Pass`, `High Pass`, `Notch`) interaktív görbével |

### Adaptív mattüveg felület
- **Auto / Sötét / Világos mód** — Enyhén deszaturált áttetsző üveghatás állítható átlátszósággal, elmosással és egyedi árnyalattal.
- **Egységes egyedi vezérlők** — Témához igazodó gombok, egyedi nyilas legördülők, kitöltött sávos vízszintes/függőleges csúszkák és vékony, nyíl nélküli görgetősávok.
- **5 beépített UI/UX profil** — `Studio Glass`, `Minimal Overlay`, `Deep Slate`, `Daylight Frost` és `Compact Streamer`.
- **Felületnagyítás (Zoom)** — A teljes munkaterület arányos skálázása `75%`–`135%` között (dupla kattintással vissza `100%`-ra).

### Késleltetés-telemetria és munkafolyamat
- **Élő késleltetés állapotsáv** — Kattints a felső sávban a **HW** vagy **BUS** értékre a motorpuffer, effekt DSP, illesztőprogram és eszközök szerinti bontásért.
- **Gyorsbillentyűk és médiabillentyűk** — Egyedi billentyűkombinációk és hardveres médiabillentyűk (Lejátszás/Szünet, Stop, Némítás/Hangerő +/-) a Media Session API segítségével.
- **Indítás és tálca dokk** — Automatikus motorindítás, indítási késleltetés, tálcára tétel a sarok `×` gombbal és kompakt lebegő dokk.
- **Beállítások központ** — Görgethető alfülekkel:
  - **Általános** — Nyelvválasztó, indítás és tálca, UI profilok, zoom, gyorsbillentyűk és elrendezés.
  - **VST2 / VST3 bővítmények** — Keresési útvonalak, húzd-és-ejtsd könyvtárimport, formátumszűrés és egyedi engedélyezés.
  - **Frissítések** — Stabil / Előzetes csatorna, kézi ellenőrzés, változásnapló és ütemezés (`Minden indításkor`, `Naponta`, `Hetente`, `Havonta`, `Soha`).
  - **Licenc** — Teljes MIT licencszöveg gyors másolással és elfogadási időbélyeggel.

### Többnyelvű támogatás (7 nyelv)
A nyelv élőben váltható a **Beállítások → Általános** oldalon lévő görgethető füllistából — a választás munkamenetek között megmarad:

`EN` English · `FR` Français · `ES` Español · `HU` Magyar · `DE` Deutsch · `ZH` 简体中文 · `JA` 日本語

---

## Gyors indítás

```bash
# Függőségek telepítése
npm install

# Fejlesztői szerver indítása a 3000-es porton
npm run dev

# Típusellenőrzés és éles build
npm run lint
npm run build

# Éles build előnézete
npm run preview
```

---

## Projektfelépítés

```text
src/
├── audio/           # Web Audio motor, DSP segédfüggvények, FX modulok, parametrikus EQ
├── components/      # FX rack, EQ szerkesztő, vizualizálók, csúszkák, VST, frissítések, licenc
├── i18n/            # Fordítási kontextus, séma és 7 nyelvi szótár
├── App.tsx          # Fő keverőpult, Rendszerhangerők, Beállítások és tálca dokk
├── hotkeys.ts       # Gyorsbillentyű- és médiabillentyű-beállítások
├── settings.ts      # Tartós beállítások, UI profilok és frissítési ütemezés
├── styles.css       # Adaptív mattüveg téma, egyedi csúszkák, gombok és görgetősávok
└── theme.ts         # Dinamikus CSS változó generátor világos/sötét témákhoz
```

---

## Dokumentáció

- [Architektúra](../ARCHITECTURE.md)
- [Fájlstruktúra](../FILE_STRUCTURE.md)
- [Build fázisok](../BUILD_PHASES.md)

---

## Licenc

Az alkalmazás az [MIT licenc](../../LICENSE) alatt érhető el.
