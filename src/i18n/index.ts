import React, { createContext, useContext } from 'react';
import { de } from './locales/de';
import { en } from './locales/en';
import { es } from './locales/es';
import { fr } from './locales/fr';
import { hu } from './locales/hu';
import { ja } from './locales/ja';
import { zh } from './locales/zh';
import { AppLanguage, LANGUAGE_OPTIONS, TranslationDict } from './types';

export type { AppLanguage, FxNodeTranslation, LanguageOption, TranslationDict } from './types';
export { LANGUAGE_OPTIONS };

const TRANSLATIONS: Record<AppLanguage, TranslationDict> = {
  en,
  fr,
  es,
  hu,
  de,
  zh,
  ja,
};

export function isSupportedLanguage(val: unknown): val is AppLanguage {
  return (
    val === 'en' ||
    val === 'fr' ||
    val === 'es' ||
    val === 'hu' ||
    val === 'de' ||
    val === 'zh' ||
    val === 'ja'
  );
}

export function getTranslations(lang: AppLanguage): TranslationDict {
  return TRANSLATIONS[lang] ?? en;
}

export function applyLanguageToDocument(lang: AppLanguage): void {
  if (typeof document !== 'undefined') {
    document.documentElement.lang = lang;
  }
}

export function translateDeviceLabel(label: string, t: TranslationDict): string {
  if (label === 'Default Microphone') return t.mixer.deviceFallbacks.defaultMic;
  if (label === 'Default Speaker') return t.mixer.deviceFallbacks.defaultSpeaker;
  if (label === 'Test Signal (Voice Synth)') return t.mixer.deviceFallbacks.testSignal;
  return label;
}

interface I18nContextValue {
  lang: AppLanguage;
  t: TranslationDict;
}

export const I18nContext = createContext<I18nContextValue>({
  lang: 'en',
  t: en,
});

export const I18nProvider: React.FC<{
  lang: AppLanguage;
  children: React.ReactNode;
}> = ({ lang, children }) => {
  const value = React.useMemo<I18nContextValue>(
    () => ({ lang, t: getTranslations(lang) }),
    [lang],
  );
  return React.createElement(I18nContext.Provider, { value }, children);
};

export function useI18n(): I18nContextValue {
  return useContext(I18nContext);
}
