import { en, fr, type TranslationKey } from './i18n.messages';

export type { TranslationKey } from './i18n.messages';
export type Locale = 'en' | 'fr';

const dictionaries: Record<Locale, Record<TranslationKey, string>> = { en, fr };

let currentLocale = $state<Locale>('en');

export function locale(): Locale {
  return currentLocale;
}

export function setLocale(next: Locale): void {
  currentLocale = next;
  if (typeof localStorage !== 'undefined') {
    localStorage.setItem('crateseek.locale', next);
  }
}

export function initLocale(): void {
  if (typeof localStorage === 'undefined') return;
  const saved = localStorage.getItem('crateseek.locale');
  if (saved === 'en' || saved === 'fr') {
    currentLocale = saved;
    return;
  }
  if (typeof navigator !== 'undefined' && navigator.language.toLowerCase().startsWith('fr')) {
    currentLocale = 'fr';
  }
}

export function t(key: TranslationKey, vars?: Record<string, string | number>): string {
  let text = dictionaries[currentLocale][key] ?? en[key] ?? key;
  if (vars) {
    for (const [name, value] of Object.entries(vars)) {
      text = text.replaceAll(`{${name}}`, String(value));
    }
  }
  return text;
}

export function translationKeys(localeName: Locale): string[] {
  return Object.keys(dictionaries[localeName]).sort();
}
