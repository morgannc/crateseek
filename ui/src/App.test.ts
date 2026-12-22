// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import type { Bootstrap, PlayerStateDto, SettingsView } from './lib/ipc';

const tauri = vi.hoisted(() => ({
  invoke: vi.fn(),
  listen: vi.fn(),
}));

vi.mock('@tauri-apps/api/core', () => ({ invoke: tauri.invoke }));
vi.mock('@tauri-apps/api/event', () => ({ listen: tauri.listen }));

import App from './App.svelte';
import { t } from './lib/i18n.svelte';

const settings: SettingsView = {
  username: 'alice',
  listen_port: 2234,
  download_dir: '/music',
  share_folders: [],
  upload_slots: 2,
  upload_speed_limit_kbps: null,
  max_search_results: 5000,
  blocked_users: [],
  feed_urls: [],
  first_run_complete: true,
  password_saved: true,
  password_available: true,
};

const bootstrap: Bootstrap = {
  settings,
  searches: [],
  transfers: [],
  shared_files: [],
  genres: [],
  connected: false,
};

const idlePlayer: PlayerStateDto = {
  queue: [],
  current: null,
  current_index: null,
  playing: false,
  position_ms: 0,
  duration_ms: null,
  volume: 1,
  error: null,
};

function mockConnectRejection(rejection: unknown): void {
  tauri.invoke.mockImplementation((command: string) => {
    if (command === 'bootstrap') return Promise.resolve(bootstrap);
    if (command === 'connect') return Promise.reject(rejection);
    if (command === 'player_state') return Promise.resolve(idlePlayer);
    return Promise.resolve(null);
  });
}

beforeEach(() => {
  tauri.invoke.mockReset();
  tauri.listen.mockReset();
  tauri.listen.mockResolvedValue(() => {});
});

afterEach(() => {
  cleanup();
});

describe('app connect errors', () => {
  it('shows the localized AppError message instead of unexpected error', async () => {
    mockConnectRejection({ code: 'LOGIN_REJECTED', message: 'bad' });
    const user = userEvent.setup();
    render(App);

    const connect = await screen.findByRole('button', { name: t('connect') });
    await user.click(connect);

    expect(await screen.findByText(t('errorLoginRejected'))).toBeTruthy();
    expect(screen.queryByText(t('errorUnexpected'))).toBeNull();
  });

  it('falls back to the localized generic message for other failures', async () => {
    mockConnectRejection(new Error('backend detail'));
    const user = userEvent.setup();
    render(App);

    const connect = await screen.findByRole('button', { name: t('connect') });
    await user.click(connect);

    expect(await screen.findByText(t('errorUnexpected'))).toBeTruthy();
    expect(screen.queryByText(/backend detail/)).toBeNull();
  });
});
