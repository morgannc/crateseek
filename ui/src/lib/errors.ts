import type { AppError } from './bindings/AppError';
import type { TranslationKey } from './i18n.messages';
import { t } from './i18n.svelte';

const ERROR_CODE_KEYS: Record<string, TranslationKey> = {
  PROTOCOL: 'errorProtocol',
  IO: 'errorIo',
  DATABASE: 'errorDatabase',
  MIGRATION: 'errorMigration',
  JSON: 'errorJson',
  TIMEOUT: 'errorTimeout',
  LOGIN_REJECTED: 'errorLoginRejected',
  LOGIN_INVALID_USERNAME: 'errorLoginInvalidUsername',
  LOGIN_EMPTY_PASSWORD: 'errorLoginEmptyPassword',
  LOGIN_INVALID_PASS: 'errorLoginInvalidPass',
  LOGIN_INVALID_VERSION: 'errorLoginInvalidVersion',
  LOGIN_SERVER_FULL: 'errorLoginServerFull',
  LOGIN_SERVER_PRIVATE: 'errorLoginServerPrivate',
  SERVER_CLOSED: 'errorServerClosed',
  CONNECTION_CLOSED: 'errorConnectionClosed',
  UNEXPECTED_SERVER: 'errorUnexpectedServer',
  LOGGED_IN_ELSEWHERE: 'errorLoggedInElsewhere',
  CHANNEL_CLOSED: 'errorChannelClosed',
  NOT_CONNECTED: 'errorNotConnected',
  INVALID_INPUT: 'errorInvalidInput',
  TRANSFER: 'errorTransfer',
  NOT_FOUND: 'errorNotFound',
  JOIN: 'errorJoin',
  AUDIO: 'errorAudio',
  NETWORK: 'errorNetwork',
  CACHE: 'errorCache',
  UNSUPPORTED: 'errorUnsupported',
  OPEN_EXTERNAL: 'errorOpenExternal',
  LOG_EXPORT: 'errorLogExport',
  BACKEND_EVENT: 'errorBackend',
};

export function isAppError(value: unknown): value is AppError {
  return (
    typeof value === 'object' &&
    value !== null &&
    typeof (value as AppError).code === 'string' &&
    typeof (value as AppError).message === 'string'
  );
}

export function translateError(error: unknown): string {
  if (isAppError(error)) {
    const code = error.code.trim().toUpperCase();
    const key = ERROR_CODE_KEYS[code];
    return key ? t(key) : t('errorUnknown', { code: code || error.code });
  }
  return t('errorUnexpected');
}
