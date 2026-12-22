import { beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

import { invoke } from '@tauri-apps/api/core';
import {
  addWishlistFromSearch, connect, isAppError, openTransferFile, ping, playerPlayTransfer,
  revealTransferFile, translateError,
} from './ipc';
import { setLocale, t } from './i18n.svelte';

const invokeMock = vi.mocked(invoke);

const KNOWN_CODES = [
  'PROTOCOL',
  'IO',
  'DATABASE',
  'MIGRATION',
  'JSON',
  'TIMEOUT',
  'LOGIN_REJECTED',
  'LOGIN_INVALID_USERNAME',
  'LOGIN_EMPTY_PASSWORD',
  'LOGIN_INVALID_PASS',
  'LOGIN_INVALID_VERSION',
  'LOGIN_SERVER_FULL',
  'LOGIN_SERVER_PRIVATE',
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

  it('maps each login rejection code to a distinct localized message with EN/FR parity', () => {
    const loginCodes = [
      'LOGIN_REJECTED',
      'LOGIN_INVALID_USERNAME',
      'LOGIN_EMPTY_PASSWORD',
      'LOGIN_INVALID_PASS',
      'LOGIN_INVALID_VERSION',
      'LOGIN_SERVER_FULL',
      'LOGIN_SERVER_PRIVATE',
    ];
    const english = loginCodes.map((code) =>
      translateError({ code, message: 'raw backend detail' }),
    );
    for (const translated of english) {
      expect(translated).not.toContain('raw backend detail');
      expect(translated.length).toBeGreaterThan(0);
    }
    expect(new Set(english).size).toBe(loginCodes.length);
    setLocale('fr');
    try {
      const french = loginCodes.map((code) =>
        translateError({ code, message: 'raw backend detail' }),
      );
      for (let index = 0; index < loginCodes.length; index += 1) {
        expect(french[index]).not.toContain('raw backend detail');
        expect(french[index]).not.toContain(loginCodes[index]);
        expect(french[index].length).toBeGreaterThan(0);
        expect(french[index]).not.toBe(english[index]);
      }
    } finally {
      setLocale('en');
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

describe('ipc rejections', () => {
  beforeEach(() => {
    invokeMock.mockReset();
  });

  it('rethrows the original AppError so connect failures translate once', async () => {
    const appError = { code: 'LOGIN_REJECTED', message: 'bad' };
    invokeMock.mockRejectedValue(appError);
    let caught: unknown;
    try {
      await connect();
    } catch (error) {
      caught = error;
    }
    expect(caught).toBe(appError);
    expect(isAppError(caught)).toBe(true);
    const message = translateError(caught);
    expect(message).toBe(t('errorLoginRejected'));
    expect(message).not.toBe(t('errorUnexpected'));
  });

  it.each([
    { code: 'INVALID_INPUT', expected: () => t('errorInvalidInput') },
    { code: 'TIMEOUT', expected: () => t('errorTimeout') },
  ])('maps $code rejections to localized text', async ({ code, expected }) => {
    invokeMock.mockRejectedValue({ code, message: 'detail' });
    let caught: unknown;
    try {
      await ping();
    } catch (error) {
      caught = error;
    }
    expect(translateError(caught)).toBe(expected());
  });

  it('forwards search wishlist, transfer file and player transfer wrappers', async () => {
    invokeMock.mockResolvedValue(undefined);
    await addWishlistFromSearch('Music/track.flac');
    await openTransferFile(4);
    await revealTransferFile(5);
    await playerPlayTransfer(6);
    expect(invokeMock).toHaveBeenNthCalledWith(1, 'add_wishlist_from_search', {
      path: 'Music/track.flac',
    });
    expect(invokeMock).toHaveBeenNthCalledWith(2, 'open_transfer_file', { id: 4 });
    expect(invokeMock).toHaveBeenNthCalledWith(3, 'reveal_transfer_file', { id: 5 });
    expect(invokeMock).toHaveBeenNthCalledWith(4, 'player_play_transfer', { id: 6 });
  });

  it('keeps non-AppError rejections intact and falls back to localized generic', async () => {
    const failure = new Error('boom');
    invokeMock.mockRejectedValue(failure);
    let caught: unknown;
    try {
      await ping();
    } catch (error) {
      caught = error;
    }
    expect(caught).toBe(failure);
    expect(translateError(caught)).toBe(t('errorUnexpected'));
  });
});
