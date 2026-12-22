import { describe, expect, it } from 'vitest';
import { requiresPasswordPrompt } from './password';

describe('password prompt', () => {
  it('prompts for a configured account without a keyring or session password', () => {
    expect(
      requiresPasswordPrompt({
        username: 'alice',
        first_run_complete: true,
        password_available: false,
        password_saved: false,
      }),
    ).toBe(true);
  });

  it('skips first run, missing usernames, and available passwords', () => {
    const base = {
      username: 'alice',
      first_run_complete: true,
      password_available: false,
      password_saved: false,
    };
    expect(requiresPasswordPrompt({ ...base, first_run_complete: false })).toBe(false);
    expect(requiresPasswordPrompt({ ...base, username: '  ' })).toBe(false);
    expect(requiresPasswordPrompt({ ...base, password_available: true })).toBe(false);
    expect(requiresPasswordPrompt({ ...base, password_saved: true })).toBe(false);
  });
});
