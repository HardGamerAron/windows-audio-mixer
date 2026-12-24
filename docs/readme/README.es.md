<div align="center">

# Windows Audio Mixer

**Mezclador de audio de baja latencia con cristal esmerilado adaptativo, rack de efectos por canal, EQ paramétrico y enrutamiento Web Audio en tiempo real.**

[English](../../README.md) · [Français](README.fr.md) · **Español** · [Magyar](README.hu.md) · [Deutsch](README.de.md) · [简体中文](README.zh.md) · [日本語](README.ja.md)

![React](https://img.shields.io/badge/React-19-64748b?style=flat-square&logo=react&logoColor=white)
![TypeScript](https://img.shields.io/badge/TypeScript-5.7-475569?style=flat-square&logo=typescript&logoColor=white)
![Vite](https://img.shields.io/badge/Vite-6-334155?style=flat-square&logo=vite&logoColor=white)
![Idiomas](https://img.shields.io/badge/i18n-7_Idiomas-6488b5?style=flat-square)
![Licencia](https://img.shields.io/badge/Licencia-MIT-4d9b7c?style=flat-square)

</div>

---

## Resumen

Windows Audio Mixer es una mesa de enrutamiento de audio limpia y ligera basada en una interfaz **cristal esmerilado adaptativa** que se ajusta a tu tema claro/oscuro del sistema y a tus colores personalizados. Crea y elimina rutas de entrada y buses de salida al instante, moldea cada canal con un **rack FX en tiempo real de 7 módulos** y **EQ paramétrico multibanda**, consulta la **latencia HW y BUS** en vivo y cambia al momento entre **7 idiomas**.

---

## Arquitectura de señal

```text
┌───────────────────┐     ┌────────────────────────────────────────────────┐     ┌────────────────────┐
│ Fuentes de entrada│ ──▶ │              Rack FX por ruta                  │ ──▶ │   Buses de salida  │
│  Mic / Línea /Aux │     │  Supresor → Gain → De-Esser → Comp → Limiter   │     │  Master / Monitor  │
│  Crear y eliminar │     │      → Transitorios → EQ paramétrico           │     │ Renombrar · Rutar  │
└───────────────────┘     └────────────────────────────────────────────────┘     └────────────────────┘
                                              │
                              ┌───────────────┴───────────────┐
                              ▼                               ▼
                   Telemetría en vivo              Panel de bandeja
                  Latencia HW / BUS real       Silencio rápido y restaurar
```

---

## Características principales

### Mezcla y enrutamiento
- **Entradas y salidas dinámicas** — Crea, elimina, renombra y reasigna rutas de entrada y buses de salida directamente desde el rack principal.
- **Canales táctiles** — Medidores dB acelerados por GPU con retención de picos opcional, ajuste con la rueda del ratón y reinicio con doble clic (`0 dB` / `100 %`).
- **Indicador claro de silencio** — Al activar **M / Silenciar**, el botón brilla en rojo y el resto del canal se atenúa y desatura sutilmente para identificar pistas silenciadas al instante.
- **Copiar y pegar ajustes** — Copia toda la cadena FX, una curva de EQ o los parámetros de un canal hacia otra entrada o salida con un clic.
- **Pestaña de volúmenes del sistema** — Canales dedicados de Volumen maestro y Micrófono con medición de picos y silencio rápido.

### Rack FX en tiempo real y EQ paramétrico
- **Ventanas flotantes redimensionables** — Arrastra y cambia el tamaño del Rack FX y del editor EQ de salida con asas en 8 direcciones.
- **7 módulos DSP integrados** — Organizados en niveles Principiante, Intermedio y Avanzado:

| Efecto | Capacidades principales |
| :--- | :--- |
| **Supresor de ruido** | Puerta adaptativa y limpieza de graves con visualizador en vivo |
| **Gain y Pan** | Ajuste de nivel, balance estéreo e inversión de fase |
| **De-Esser** | Detección y reducción de sibilancia con modos de escucha y delta |
| **Compresor** | Umbral, ratio, ataque, liberación, knee y medidor de reducción de ganancia |
| **Limitador** | Protección de techo de pico y control rápido de liberación |
| **Moldeador de transitorios** | Ajuste de ataque y sustain con envolvente en tiempo real |
| **EQ paramétrico** | Filtros biquad multibanda (`Peak`, `Low Shelf`, `High Shelf`, `Low Pass`, `High Pass`, `Notch`) con curva interactiva |

### Interfaz de cristal esmerilado adaptativo
- **Modos Auto / Oscuro / Claro** — Cristal translúcido desaturado con opacidad, desenfoque y selector de tinte ajustables.
- **Controles personalizados unificados** — Botones, desplegables con chevrones adaptativos, deslizadores horizontales/verticales con pista rellena y barras de desplazamiento finas sin flechas.
- **5 ajustes preestablecidos de UI/UX** — `Studio Glass`, `Minimal Overlay`, `Deep Slate`, `Daylight Frost` y `Compact Streamer`.
- **Zoom de interfaz** — Escala todo el espacio de trabajo del `75 %` al `135 %` (doble clic para restablecer al `100 %`).

### Telemetría de latencia y flujo de trabajo
- **Barra de latencia en vivo** — Pulsa **HW** o **BUS** en la barra superior para ver el desglose entre búfer del motor, DSP de efectos, controlador y dispositivos.
- **Atajos y teclas multimedia** — Asigna atajos de teclado y teclas multimedia (Reproducir/Pausa, Detener, Silenciar/Volumen +/-) mediante la API Media Session.
- **Inicio y bandeja** — Configura inicio automático del motor, retraso de arranque, minimizar a la bandeja con la `×` y un dock flotante rápido.
- **Centro de configuración** — Subpestañas desplazables que cubren:
  - **General** — Selector de idioma, inicio y bandeja, ajustes UI, zoom, atajos y visualización.
  - **Plugins VST2 / VST3** — Rutas de búsqueda, importación por arrastrar y soltar, filtros por formato y activación individual.
  - **Actualizaciones** — Canales Estable / Prelanzamiento, búsqueda manual, historial de cambios y frecuencia (`En cada inicio`, `Cada día`, `Cada semana`, `Cada mes`, `Nunca`).
  - **Licencia** — Texto completo de la licencia MIT con copia rápida y registro de aceptación.

### Soporte multilingüe (7 idiomas)
Cambia de idioma en vivo desde **Configuración → General** mediante la lista desplazable — tu preferencia se guarda entre sesiones:

`EN` English · `FR` Français · `ES` Español · `HU` Magyar · `DE` Deutsch · `ZH` 简体中文 · `JA` 日本語

---

## Inicio rápido

```bash
# Instalar dependencias
npm install

# Iniciar el servidor de desarrollo en el puerto 3000
npm run dev

# Comprobar tipos y compilar para producción
npm run lint
npm run build

# Previsualizar la compilación de producción
npm run preview
```

---

## Estructura del proyecto

```text
src/
├── audio/           # Motor Web Audio, utilidades DSP, nodos FX y cálculos de EQ
├── components/      # Rack FX, editor EQ, visualizadores, sliders, VST, actualizaciones y licencia
├── i18n/            # Contexto de traducción, esquema y 7 diccionarios de idioma
├── App.tsx          # Mesa principal, Volúmenes del sistema, Configuración y dock de bandeja
├── hotkeys.ts       # Atajos de teclado y preajustes de teclas multimedia
├── settings.ts      # Configuración persistente, preajustes UI y programación de actualizaciones
├── styles.css       # Tema de cristal esmerilado, controles personalizados y barras de desplazamiento
└── theme.ts         # Generador dinámico de tokens CSS para temas claro y oscuro
```

---

## Documentación

- [Arquitectura](../ARCHITECTURE.md)
- [Estructura de archivos](../FILE_STRUCTURE.md)
- [Fases de compilación](../BUILD_PHASES.md)

---

## Licencia

Distribuido bajo la [Licencia MIT](../../LICENSE).
