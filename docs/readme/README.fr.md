<div align="center">

# Windows Audio Mixer

**Mixeur audio à faible latence avec effet verre dépoli adaptatif, rack d'effets par canal, égaliseur paramétrique et routage Web Audio en temps réel.**

[English](../../README.md) · **Français** · [Español](README.es.md) · [Magyar](README.hu.md) · [Deutsch](README.de.md) · [简体中文](README.zh.md) · [日本語](README.ja.md)

![React](https://img.shields.io/badge/React-19-64748b?style=flat-square&logo=react&logoColor=white)
![TypeScript](https://img.shields.io/badge/TypeScript-5.7-475569?style=flat-square&logo=typescript&logoColor=white)
![Vite](https://img.shields.io/badge/Vite-6-334155?style=flat-square&logo=vite&logoColor=white)
![Langues](https://img.shields.io/badge/i18n-7_Langues-6488b5?style=flat-square)
![Licence](https://img.shields.io/badge/Licence-MIT-4d9b7c?style=flat-square)

</div>

---

## Aperçu

Windows Audio Mixer est une console de routage audio légère et épurée, bâtie autour d'une interface **verre dépoli adaptative** qui s'accorde automatiquement à votre thème système (clair/sombre) et à vos teintes personnalisées. Créez et supprimez librement vos entrées et bus de sortie, sculptez chaque canal avec un **rack FX temps réel à 7 modules** et un **égaliseur paramétrique multibande**, surveillez la **latence HW et BUS** en direct et basculez instantanément entre **7 langues**.

---

## Architecture du signal

```text
┌───────────────────┐     ┌────────────────────────────────────────────────┐     ┌────────────────────┐
│  Sources d'entrée │ ──▶ │             Rack FX par canal                  │ ──▶ │   Bus de sortie    │
│  Mic / Ligne /Aux │     │  Supp. bruit → Gain → De-Esser → Comp → Limit. │     │  Master / Moniteur │
│  Créer & supprimer│     │      → Transitoires → Égaliseur paramétrique   │     │  Renommer · Router │
└───────────────────┘     └────────────────────────────────────────────────┘     └────────────────────┘
                                              │
                              ┌───────────────┴───────────────┐
                              ▼                               ▼
                    Télémétrie temps réel            Mini-dock système
                   Latence HW / BUS directe       Muet rapide & restaurer
```

---

## Fonctionnalités clés

### Mixage et routage
- **Entrées et sorties dynamiques** — Créez, supprimez, renommez et réassignez vos routes d'entrée et bus de sortie directement depuis le rack principal.
- **Tranches tactiles** — Vumètres dB fluides accélérés par le GPU avec maintien de crête optionnel, réglage à la molette et réinitialisation par double-clic (`0 dB` / `100 %`).
- **État muet évident** — Activer **M / Muet** fait briller le bouton en rouge tout en atténuant et désaturant subtilement le reste de la tranche pour repérer les pistes muettes d'un coup d'œil.
- **Copier-coller des réglages** — Copiez une chaîne d'effets complète, une courbe d'EQ ou les paramètres d'un canal vers une autre entrée ou sortie en un clic.
- **Onglet Volumes système** — Tranches dédiées Volume principal et Microphone avec mesure de crête et bouton Muet rapide.

### Rack FX temps réel et égaliseur paramétrique
- **Fenêtres flottantes redimensionnables** — Déplacez et redimensionnez le Rack FX et l'éditeur d'EQ de sortie grâce aux poignées dans 8 directions.
- **7 modules DSP intégrés** — Organisés par niveaux Débutant, Intermédiaire et Avancé :

| Effet | Capacités principales |
| :--- | :--- |
| **Suppression de bruit** | Réduction adaptative et nettoyage des grondements avec visualiseur en direct |
| **Gain & Pan** | Réglage de niveau, balance stéréo et inversion de phase |
| **De-Esser** | Détection et atténuation des sibilances avec modes écoute et delta |
| **Compresseur** | Seuil, ratio, attaque, relâchement, knee et jauge de réduction de gain |
| **Limiteur** | Protection des crêtes et contrôle rapide du relâchement |
| **Modeleur de transitoires** | Mise en forme de l'attaque et du sustain avec enveloppe temps réel |
| **Égaliseur paramétrique** | Filtres biquad multibandes (`Peak`, `Low Shelf`, `High Shelf`, `Low Pass`, `High Pass`, `Notch`) avec courbe interactive |

### Interface verre dépoli adaptative
- **Modes Auto / Sombre / Clair** — Verre translucide désaturé avec réglage de l'opacité, du flou et de la couleur d'accent.
- **Contrôles personnalisés unifiés** — Boutons, listes déroulantes avec chevrons adaptatifs, curseurs horizontaux/verticaux à piste remplie et barres de défilement fines sans flèches.
- **5 préréglages UI/UX intégrés** — `Studio Glass`, `Minimal Overlay`, `Deep Slate`, `Daylight Frost` et `Compact Streamer`.
- **Zoom d'interface** — Redimensionnez tout l'espace de travail de `75 %` à `135 %` (double-clic pour réinitialiser à `100 %`).

### Télémétrie de latence et productivité
- **Barre d'état de latence en direct** — Cliquez sur **HW** ou **BUS** dans la barre supérieure pour afficher le détail entre moteur audio, DSP des effets, pilote et périphériques.
- **Raccourcis clavier et touches multimédias** — Associez vos raccourcis personnalisés et touches multimédias matérielles (Lecture/Pause, Arrêt, Muet/Volume +/-) via l'API Media Session.
- **Démarrage et mini-dock** — Configurez le démarrage automatique du moteur, le délai au lancement, la réduction dans la zone de notification au clic sur `×` et le mini-dock flottant.
- **Centre de paramètres** — Sous-onglets défilants regroupant :
  - **Général** — Sélecteur de langue, démarrage et dock, préréglages UI, zoom, raccourcis et affichage.
  - **Plugins VST2 / VST3** — Gestion des chemins de recherche, import par glisser-déposer, filtrage par format et activation individuelle.
  - **Mises à jour** — Canaux Stable / Pré-version, vérification manuelle, historique des notes et planification (`À chaque démarrage`, `Chaque jour`, `Chaque semaine`, `Chaque mois`, `Jamais`).
  - **Licence** — Texte complet de la licence MIT avec copie rapide et suivi de la date d'acceptation.

### Support multilingue (7 langues)
Changez de langue à la volée dans **Paramètres → Général** via le sélecteur défilant — votre choix est conservé entre les sessions :

`EN` English · `FR` Français · `ES` Español · `HU` Magyar · `DE` Deutsch · `ZH` 简体中文 · `JA` 日本語

---

## Démarrage rapide

```bash
# Installer les dépendances
npm install

# Lancer le serveur de développement sur le port 3000
npm run dev

# Vérifier les types et compiler pour la production
npm run lint
npm run build

# Prévisualiser le build de production
npm run preview
```

---

## Structure du projet

```text
src/
├── audio/           # Moteur Web Audio, outils DSP, modules FX, calculs EQ paramétrique
├── components/      # Rack FX, éditeur EQ, visualiseurs, curseurs, VST, mises à jour, licence
├── i18n/            # Contexte de traduction, schéma et 7 dictionnaires de langues
├── App.tsx          # Console principale, Volumes système, Paramètres et Mini-dock
├── hotkeys.ts       # Préréglages de raccourcis clavier et touches multimédias
├── settings.ts      # Préférences persistantes, préréglages UI et planification des mises à jour
├── styles.css       # Thème verre dépoli adaptatif, curseurs, boutons et barres de défilement
└── theme.ts         # Générateur dynamique de jetons CSS clair/sombre
```

---

## Documentation

- [Architecture](../ARCHITECTURE.md)
- [Structure des fichiers](../FILE_STRUCTURE.md)
- [Phases de build](../BUILD_PHASES.md)

---

## Licence

Distribué sous [Licence MIT](../../LICENSE).
