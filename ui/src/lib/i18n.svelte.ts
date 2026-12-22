import { en, fr, type TranslationKey } from './i18n.messages';

export type { TranslationKey } from './i18n.messages';
export type Locale = 'en' | 'fr';

const dictionaries: Record<Locale, Record<TranslationKey, string>> = { en, fr };

let currentLocale = $state<Locale>('en');

function applyDocumentLang(next: Locale): void {
  if (typeof document !== 'undefined') {
    document.documentElement.lang = next;
  }
}

export function locale(): Locale {
  return currentLocale;
}

export function setLocale(next: Locale): void {
  currentLocale = next;
  applyDocumentLang(next);
  if (typeof localStorage !== 'undefined') {
    localStorage.setItem('crateseek.locale', next);
  }
}

export function initLocale(): void {
  if (typeof localStorage !== 'undefined') {
    const saved = localStorage.getItem('crateseek.locale');
    if (saved === 'en' || saved === 'fr') {
      currentLocale = saved;
    } else if (typeof navigator !== 'undefined' && navigator.language.toLowerCase().startsWith('fr')) {
      currentLocale = 'fr';
    }
  }
  applyDocumentLang(currentLocale);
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
