import { describe, expect, it } from 'vitest';
import { isAppError, translateError } from './ipc';

describe('translateError', () => {
  it('formats AppError codes and messages', () => {
    expect(translateError({ code: 'DB', message: 'locked' })).toBe('DB: locked');
  });

  it('passes through Error messages', () => {
    expect(translateError(new Error('boom'))).toBe('boom');
  });

  it('falls back for unknown values', () => {
    expect(translateError('nope')).toBe('unexpected error');
  });

  it('rejects non AppError shapes', () => {
    expect(isAppError({ code: 'DB' })).toBe(false);
    expect(isAppError(null)).toBe(false);
  });
});
