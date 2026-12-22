// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { act, cleanup, fireEvent, render, screen, waitFor } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import type {
  PlayerStateDto,
  SearchFiltersDto,
  SearchResultDto,
  SearchTabDto,
  TransferDto,
} from './ipc';

const mocks = vi.hoisted(() => ({
  resolveGenre: vi.fn(),
  playerState: vi.fn(),
  playerToggle: vi.fn(),
  playerNext: vi.fn(),
  playerPrevious: vi.fn(),
  playerStop: vi.fn(),
  playerSeek: vi.fn(),
  playerSetVolume: vi.fn(),
  listWishlist: vi.fn(),
  addWishlistItem: vi.fn(),
  deleteWishlistItem: vi.fn(),
}));

vi.mock('./ipc', () => ({
  resolveGenre: mocks.resolveGenre,
  playerState: mocks.playerState,
  playerToggle: mocks.playerToggle,
  playerNext: mocks.playerNext,
  playerPrevious: mocks.playerPrevious,
  playerStop: mocks.playerStop,
  playerSeek: mocks.playerSeek,
  playerSetVolume: mocks.playerSetVolume,
  listWishlist: mocks.listWishlist,
  addWishlistItem: mocks.addWishlistItem,
  deleteWishlistItem: mocks.deleteWishlistItem,
  translateError: (error: unknown) =>
    error instanceof Error ? error.message : String(error),
}));

import StatusBar from './components/StatusBar.svelte';
import SearchView from './views/SearchView.svelte';
import TransfersView from './views/TransfersView.svelte';
import WishlistView from './views/WishlistView.svelte';

const filters: SearchFiltersDto = {
  text: 'blue in green',
  excluded_words: [],
  format: null,
  min_bitrate: null,
  min_size: null,
  max_size: null,
  free_slot_only: false,
  min_score: 75,
};

const result: SearchResultDto = {
  username: 'alice',
  path: 'Music/Miles Davis/Blue in Green.flac',
  size: 5 * 1024 * 1024,
  format: 'flac',
  bitrate: 900,
  duration: 337,
  free_slot: true,
  upload_speed: 120,
  queue_length: 0,
  score: {
    total: 92,
    format_bitrate: 50,
    consistency: 15,
    availability: 27,
    max_format_bitrate: 50,
    max_consistency: 15,
    max_availability: 35,
    free_slot: 15,
    queue: 7,
    upload_speed: 5,
    inconsistent: false,
    warning: null,
  },
};

const searchTab: SearchTabDto = {
  id: 1,
  filters,
  query: 'blue in green',
  token: null,
  results: [result],
  result_count: 1,
  stopped: true,
  truncated: false,
  created_at: 1700000000,
};

const download: TransferDto = {
  id: 7,
  direction: 'download',
  username: 'alice',
  remote_path: 'Music/Miles Davis/Blue in Green.flac',
  local_path: '/downloads/Blue in Green.flac',
  size: 5 * 1024 * 1024,
  offset: 2 * 1024 * 1024,
  state: 'transferring',
  error: null,
  token: null,
};

const track = {
  id: 'track-1',
  title: 'Blue in Green',
  artist: 'Miles Davis',
  duration_ms: 337000,
  is_preview: false,
};

const playerState: PlayerStateDto = {
  queue: [track],
  current: track,
  current_index: 0,
  playing: false,
  position_ms: 12000,
  duration_ms: 337000,
  volume: 0.8,
  error: null,
};

function makeSearchProps() {
  const on_start = vi.fn((_next: SearchFiltersDto) => Promise.resolve());
  const on_stop = vi.fn((_id: number) => Promise.resolve());
  const on_select = vi.fn((_id: number) => {});
  const on_download = vi.fn((_username: string, _path: string, _size: number) =>
    Promise.resolve(),
  );
  const on_browse = vi.fn((_username: string) => Promise.resolve());
  const on_add_wishlist = vi.fn((_path: string) => Promise.resolve());
  return { on_start, on_stop, on_select, on_download, on_browse, on_add_wishlist };
}

beforeEach(() => {
  vi.resetAllMocks();
  mocks.resolveGenre.mockResolvedValue('jazz');
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe('search smoke', () => {
  it('submits search filters including text and minimum score', async () => {
    const user = userEvent.setup();
    const handlers = makeSearchProps();
    render(SearchView, {
      props: {
        searches: [],
        genres: [{ id: 'jazz', label: 'Jazz' }],
        active_id: null,
        busy: false,
        error: null,
        ...handlers,
      },
    });

    await user.type(screen.getByLabelText('Words to find'), 'blue in green');
    await user.type(screen.getByLabelText('Min score (0–100)'), '75');
    await user.click(screen.getByRole('button', { name: 'Search' }));

    await waitFor(() => expect(handlers.on_start).toHaveBeenCalledTimes(1));
    expect(handlers.on_start).toHaveBeenCalledWith(filters);
  });

  it('renders a result score and triggers download on row activation', async () => {
    const user = userEvent.setup();
    const handlers = makeSearchProps();
    render(SearchView, {
      props: {
        searches: [searchTab],
        genres: [{ id: 'jazz', label: 'Jazz' }],
        active_id: 1,
        busy: false,
        error: null,
        ...handlers,
      },
    });

    const score = await screen.findByText('92');
    expect(score.closest('[role="cell"]')?.getAttribute('title')).toContain(
      'Format/bitrate: 50/50',
    );

    const row = screen.getByRole('row', { name: /alice/ });
    await user.dblClick(row);

    await waitFor(() =>
      expect(handlers.on_download).toHaveBeenCalledWith(
        'alice',
        'Music/Miles Davis/Blue in Green.flac',
        5 * 1024 * 1024,
      ),
    );
  });

  it('groups results by user and reuses download and browse actions', async () => {
    const user = userEvent.setup();
    const handlers = makeSearchProps();
    render(SearchView, {
      props: {
        searches: [searchTab],
        genres: [{ id: 'jazz', label: 'Jazz' }],
        active_id: 1,
        busy: false,
        error: null,
        ...handlers,
      },
    });

    await user.click(screen.getByRole('button', { name: 'Grouped by user' }));
    const group = screen.getByRole('button', { name: /alice/ });
    expect(group.getAttribute('aria-expanded')).toBe('false');
    expect(screen.queryByText('Music/Miles Davis/Blue in Green.flac')).toBeNull();

    await user.click(group);
    expect(group.getAttribute('aria-expanded')).toBe('true');
    expect(await screen.findByText('Blue in Green.flac')).toBeTruthy();
    expect(screen.getByText('Music/Miles Davis')).toBeTruthy();
    const score = screen.getByText('92');
    expect(score.getAttribute('title')).toContain('Format/bitrate: 50/50');

    await user.click(screen.getByRole('button', { name: 'Download' }));
    expect(handlers.on_download).toHaveBeenCalledWith(
      'alice',
      'Music/Miles Davis/Blue in Green.flac',
      5 * 1024 * 1024,
    );
    await user.click(screen.getByRole('button', { name: 'Browse user' }));
    expect(handlers.on_browse).toHaveBeenCalledWith('alice');
    await user.click(screen.getByRole('button', { name: 'Add to wishlist' }));
    expect(handlers.on_add_wishlist).toHaveBeenCalledWith(
      'Music/Miles Davis/Blue in Green.flac',
    );
  });

  it('shows folder and filename separately in flat view and adds to wishlist', async () => {
    const user = userEvent.setup();
    const handlers = makeSearchProps();
    render(SearchView, {
      props: {
        searches: [searchTab],
        genres: [{ id: 'jazz', label: 'Jazz' }],
        active_id: 1,
        busy: false,
        error: null,
        ...handlers,
      },
    });

    expect(await screen.findByRole('columnheader', { name: /Folder/ })).toBeTruthy();
    expect(screen.getByText('Music/Miles Davis')).toBeTruthy();
    expect(screen.getByText('Blue in Green.flac')).toBeTruthy();

    const row = screen.getByRole('row', { name: /alice/ });
    await fireEvent.contextMenu(row);
    await user.click(await screen.findByRole('menuitem', { name: 'Add to wishlist' }));
    await waitFor(() =>
      expect(handlers.on_add_wishlist).toHaveBeenCalledWith(
        'Music/Miles Davis/Blue in Green.flac',
      ),
    );

    await user.click(row);
    const addButton = await screen.findByRole('button', { name: 'Add to wishlist' });
    await user.click(addButton);
    await waitFor(() => expect(handlers.on_add_wishlist).toHaveBeenCalledTimes(2));
  });
});

describe('transfers smoke', () => {
  it('renders a download and runs transfer actions', async () => {
    const user = userEvent.setup();
    const on_pause = vi.fn((_id: number) => {});
    const on_resume = vi.fn((_id: number) => {});
    const on_retry = vi.fn((_id: number) => {});
    const on_cancel = vi.fn((_id: number) => {});
    const on_open_file = vi.fn((_id: number) => {});
    const on_reveal_file = vi.fn((_id: number) => {});
    const on_play = vi.fn((_id: number) => {});
    render(TransfersView, {
      props: {
        transfers: [download],
        error: null,
        loading: false,
        on_pause,
        on_resume,
        on_retry,
        on_cancel,
        on_open_file,
        on_reveal_file,
        on_play,
      },
    });

    expect(screen.getByText('alice')).toBeTruthy();
    expect(screen.getByText('Transferring')).toBeTruthy();
    expect(screen.getByText('5.00 MB')).toBeTruthy();
    expect(screen.getByText('2.00 MB · 40%')).toBeTruthy();
    expect(screen.getByText('—')).toBeTruthy();

    await user.click(screen.getByText('Blue in Green.flac'));
    const pause = await screen.findByRole('button', { name: 'Pause' });
    expect((pause as HTMLButtonElement).disabled).toBe(false);
    await user.click(pause);
    expect(on_pause).toHaveBeenCalledWith(7);

    await user.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(on_cancel).toHaveBeenCalledWith(7);
    expect(screen.queryByRole('button', { name: 'Open file' })).toBeNull();
  });

  it('shows completed download actions in the action bar', async () => {
    const user = userEvent.setup();
    const on_open_file = vi.fn((_id: number) => {});
    const on_reveal_file = vi.fn((_id: number) => {});
    const on_play = vi.fn((_id: number) => {});
    const completed: TransferDto = {
      ...download,
      id: 8,
      state: 'completed',
      offset: download.size,
      local_path: '/downloads/Blue in Green.flac',
    };
    render(TransfersView, {
      props: {
        transfers: [completed],
        error: null,
        loading: false,
        on_pause: vi.fn(),
        on_resume: vi.fn(),
        on_retry: vi.fn(),
        on_cancel: vi.fn(),
        on_open_file,
        on_reveal_file,
        on_play,
      },
    });

    await user.click(screen.getByText('Blue in Green.flac'));
    await user.click(await screen.findByRole('button', { name: 'Play' }));
    await user.click(screen.getByRole('button', { name: 'Open file' }));
    await user.click(screen.getByRole('button', { name: 'Show in folder' }));
    expect(on_play).toHaveBeenCalledWith(8);
    expect(on_open_file).toHaveBeenCalledWith(8);
    expect(on_reveal_file).toHaveBeenCalledWith(8);
  });
});

describe('wishlist smoke', () => {
  it('renders the wishlist view and searches a saved item', async () => {
    const user = userEvent.setup();
    mocks.listWishlist.mockResolvedValue([
      {
        id: 1,
        artist: 'Miles Davis',
        title: 'Kind of Blue',
        cover_provider: null,
        cover_release_id: null,
        note: null,
        owned: false,
        created_at: 1700000000,
      },
    ]);
    const on_search = vi.fn();
    render(WishlistView, { props: { transfers: [], on_search } });

    expect(await screen.findByRole('heading', { name: 'Wishlist' })).toBeTruthy();
    expect(await screen.findByText('Kind of Blue')).toBeTruthy();
    await user.click(screen.getByRole('button', { name: 'Search' }));
    expect(on_search).toHaveBeenCalledWith('Miles Davis Kind of Blue');
  });
});

describe('player smoke', () => {
  it('shows the current track, toggles playback and clears its interval on unmount', async () => {
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] });
    mocks.playerState.mockResolvedValue(playerState);
    mocks.playerToggle.mockResolvedValue({ ...playerState, playing: true });
    const on_connect = vi.fn();

    const { unmount } = render(StatusBar, { props: { connected: false, on_connect } });

    expect(await screen.findByText('Blue in Green — Miles Davis')).toBeTruthy();
    expect(vi.getTimerCount()).toBeGreaterThan(0);

    const play = await screen.findByRole('button', { name: 'Play' });
    expect((play as HTMLButtonElement).disabled).toBe(false);
    await fireEvent.click(play);

    await waitFor(() => expect(mocks.playerToggle).toHaveBeenCalledTimes(1));
    expect(await screen.findByRole('button', { name: 'Pause' })).toBeTruthy();

    unmount();
    await act();
    expect(vi.getTimerCount()).toBe(0);
  });
});
