import { describe, expect, it } from 'vitest';
import { isAppError, translateError } from './ipc';
import { setLocale, t } from './i18n.svelte';

const KNOWN_CODES = [
  'PROTOCOL',
  'IO',
  'DATABASE',
  'MIGRATION',
  'JSON',
  'TIMEOUT',
  'LOGIN_REJECTED',
  'SERVER_CLOSED',
  'CONNECTION_CLOSED',
  'UNEXPECTED_SERVER',
  'LOGGED_IN_ELSEWHERE',
  'CHANNEL_CLOSED',
  'NOT_CONNECTED',
  'INVALID_INPUT',
  'TRANSFER',
  'NOT_FOUND',
  'JOIN',
  'AUDIO',
  'NETWORK',
  'CACHE',
  'UNSUPPORTED',
  'OPEN_EXTERNAL',
  'LOG_EXPORT',
  'BACKEND_EVENT',
];

describe('translateError', () => {
  it('maps every known AppError code to a localized generic message', () => {
    for (const code of KNOWN_CODES) {
      const translated = translateError({ code, message: 'internal english detail' });
      expect(translated).not.toContain('internal english detail');
      expect(translated).not.toContain(code);
      expect(translated.length).toBeGreaterThan(0);
    }
  });

  it('uses localized fallback for unknown codes', () => {
    const translated = translateError({ code: 'SOMETHING_NEW', message: 'dev text' });
    expect(translated).toBe(t('errorUnknown', { code: 'SOMETHING_NEW' }));
    expect(translated).not.toContain('dev text');
  });

  it('switches mapped codes to French', () => {
    setLocale('fr');
    try {
      expect(translateError({ code: 'TIMEOUT', message: 'timed out' })).toBe(t('errorTimeout'));
    } finally {
      setLocale('en');
    }
  });

  it('uses localized fallback for Error values', () => {
    const translated = translateError(new Error('boom'));
    expect(translated).toBe(t('errorUnexpected'));
    expect(translated).not.toContain('boom');
  });

  it('localizes backend event errors', () => {
    const translated = translateError({ code: 'BACKEND_EVENT', message: 'internal detail' });
    expect(translated).toBe(t('errorBackend'));
    expect(translated).not.toContain('internal detail');
    setLocale('fr');
    try {
      expect(translateError({ code: 'BACKEND_EVENT', message: 'internal detail' })).toBe(t('errorBackend'));
      expect(t('errorBackend')).not.toBe('The background service reported an error.');
    } finally {
      setLocale('en');
    }
  });

  it('falls back for unknown values', () => {
    expect(translateError('nope')).toBe(t('errorUnexpected'));
  });

  it('rejects non AppError shapes', () => {
    expect(isAppError({ code: 'DB' })).toBe(false);
    expect(isAppError(null)).toBe(false);
  });
});
