import { describe, expect, it } from 'vitest';
import {
  canMoveItem,
  canResolvePreviewSource,
  clampSeek,
  clampVolume,
  completedDownloadCandidates,
  coverRef,
  formatDurationMs,
  formatPlayerTime,
  formatTimestamp,
  hasPreviewUrl,
  moveItemIds,
  optionalText,
  playerTrackLabel,
  providerLabelKey,
  providerSupportsKind,
  providersForKind,
  sharedFileCandidates,
  wishlistSearchQuery,
} from './phase4';
import type { FollowProviderDto, TransferDto } from './ipc';

describe('playlist reorder helpers', () => {
  const items = [{ id: 10 }, { id: 20 }, { id: 30 }, { id: 40 }];

  it('moves items up and down without mutating the input', () => {
    expect(moveItemIds(items, 2, 'up')).toEqual([10, 30, 20, 40]);
    expect(moveItemIds(items, 1, 'down')).toEqual([10, 30, 20, 40]);
    expect(items.map((item) => item.id)).toEqual([10, 20, 30, 40]);
  });

  it('keeps the order when a move is out of bounds', () => {
    expect(moveItemIds(items, 0, 'up')).toEqual([10, 20, 30, 40]);
    expect(moveItemIds(items, 3, 'down')).toEqual([10, 20, 30, 40]);
    expect(moveItemIds(items, -1, 'down')).toEqual([10, 20, 30, 40]);
    expect(moveItemIds([], 0, 'up')).toEqual([]);
  });

  it('reports when an item can move', () => {
    expect(canMoveItem(0, 4, 'up')).toBe(false);
    expect(canMoveItem(1, 4, 'up')).toBe(true);
    expect(canMoveItem(2, 4, 'down')).toBe(true);
    expect(canMoveItem(3, 4, 'down')).toBe(false);
  });
});

describe('wishlist helpers', () => {
  it('builds a trimmed search query', () => {
    expect(wishlistSearchQuery('  Miles Davis ', '  Kind of Blue ')).toBe('Miles Davis Kind of Blue');
    expect(wishlistSearchQuery(' Artist ', '   ')).toBe('Artist');
    expect(wishlistSearchQuery('', '')).toBe('');
  });

  it('normalizes optional inputs', () => {
    expect(optionalText('  note ')).toBe('note');
    expect(optionalText('   ')).toBeNull();
  });
});

describe('follow provider helpers', () => {
  const providers: FollowProviderDto[] = [
    { provider: 'musicbrainz', supports_artist: true, supports_label: true },
    { provider: 'deezer', supports_artist: true, supports_label: false },
    { provider: 'itunes', supports_artist: true, supports_label: false },
    { provider: 'labelonly', supports_artist: false, supports_label: true },
  ];

  it('filters by capability for each kind', () => {
    expect(providersForKind(providers, 'label').map((item) => item.provider)).toEqual([
      'musicbrainz',
      'labelonly',
    ]);
    expect(providersForKind(providers, 'artist').map((item) => item.provider)).toEqual([
      'musicbrainz',
      'deezer',
      'itunes',
    ]);
  });

  it('checks support per provider', () => {
    expect(providerSupportsKind(providers[0]!, 'label')).toBe(true);
    expect(providerSupportsKind(providers[1]!, 'label')).toBe(false);
    expect(providerSupportsKind(providers[1]!, 'artist')).toBe(true);
  });

  it('maps known provider ids to translation keys', () => {
    expect(providerLabelKey('musicbrainz')).toBe('newsSourceMusicBrainz');
    expect(providerLabelKey('deezer')).toBe('newsSourceDeezer');
    expect(providerLabelKey('unknown')).toBeNull();
  });
});

describe('local quick-add candidates', () => {
  it('collects unique shared files and prefers local_path when present', () => {
    const candidates = sharedFileCandidates([
      { path: '/shares/a.flac', title: 'Track A', artist: 'Artist A' },
      { path: '/shares/a.flac', title: 'Duplicate', artist: null },
      { path: '/shares/b.mp3', title: null, artist: 'Artist B' },
      { path: '/ignored', title: 'Ignored', artist: null, local_path: '/local/c.mp3' },
      { path: '/ignored2', title: 'Blank', artist: null, local_path: '  ' },
    ]);
    expect(candidates.map((item) => item.path)).toEqual([
      '/shares/a.flac',
      '/shares/b.mp3',
      '/local/c.mp3',
      '/ignored2',
    ]);
    expect(candidates[0]!.label).toBe('Artist A — Track A');
    expect(candidates[1]!.label).toBe('Artist B');
    expect(candidates[2]!.title).toBe('Ignored');
  });

  it('keeps only completed download transfers with local paths', () => {
    const base: TransferDto = {
      id: 1,
      direction: 'download',
      username: 'peer',
      remote_path: 'music/song.flac',
      local_path: '/downloads/song.flac',
      size: 100,
      offset: 100,
      state: 'completed',
      error: null,
      token: null,
    };
    const candidates = completedDownloadCandidates([
      base,
      { ...base, id: 2, state: 'transferring' },
      { ...base, id: 3, direction: 'upload' },
      { ...base, id: 4, local_path: '  ' },
      { ...base, id: 5, local_path: '/downloads/song.flac' },
    ]);
    expect(candidates).toHaveLength(1);
    expect(candidates[0]).toEqual({
      path: '/downloads/song.flac',
      title: null,
      artist: null,
      label: 'song.flac',
    });
  });
});

describe('phase4 formatting helpers', () => {
  it('formats cover refs only when both parts exist', () => {
    expect(coverRef(' deezer ', ' 123 ')).toEqual({ provider: 'deezer', release_id: '123' });
    expect(coverRef(null, '123')).toBeNull();
    expect(coverRef('deezer', '  ')).toBeNull();
  });

  it('formats playlist durations from milliseconds', () => {
    expect(formatDurationMs(0)).toBe('0:00');
    expect(formatDurationMs(125_000)).toBe('2:05');
    expect(formatDurationMs(3_661_000)).toBe('1:01:01');
    expect(formatDurationMs(null)).toBe('—');
    expect(formatDurationMs(-1)).toBe('—');
  });

  it('formats unix timestamps with a fallback', () => {
    expect(formatTimestamp(null)).toBe('—');
    expect(formatTimestamp(0)).toBe('—');
    expect(formatTimestamp(1_700_000_000)).not.toBe('—');
  });
});

describe('player helpers', () => {
  it('formats player positions as m:ss', () => {
    expect(formatPlayerTime(0)).toBe('0:00');
    expect(formatPlayerTime(65_000)).toBe('1:05');
    expect(formatPlayerTime(599_000)).toBe('9:59');
    expect(formatPlayerTime(null)).toBe('—');
    expect(formatPlayerTime(-10)).toBe('—');
    expect(formatPlayerTime(Number.NaN)).toBe('—');
  });

  it('clamps volume between 0 and 1', () => {
    expect(clampVolume(-0.5)).toBe(0);
    expect(clampVolume(0.42)).toBe(0.42);
    expect(clampVolume(1.7)).toBe(1);
    expect(clampVolume(Number.NaN)).toBe(0);
  });

  it('clamps seek positions against duration', () => {
    expect(clampSeek(-100, 10_000)).toBe(0);
    expect(clampSeek(2500.6, 10_000)).toBe(2501);
    expect(clampSeek(20_000, 10_000)).toBe(10_000);
    expect(clampSeek(20_000, null)).toBe(20_000);
  });

  it('labels tracks from title and artist', () => {
    expect(
      playerTrackLabel({
        id: 'a',
        title: 'Blue in Green',
        artist: 'Miles Davis',
        duration_ms: 337_000,
        is_preview: false,
      }),
    ).toBe('Blue in Green — Miles Davis');
    expect(
      playerTrackLabel({
        id: 'b',
        title: ' ',
        artist: 'Artist',
        duration_ms: null,
        is_preview: true,
      }),
    ).toBe('Artist');
    expect(playerTrackLabel(null)).toBe('');
  });

  it('detects a usable preview url', () => {
    expect(hasPreviewUrl({ preview_url: 'https://example.test/preview.mp3' })).toBe(true);
    expect(hasPreviewUrl({ preview_url: '   ' })).toBe(false);
    expect(hasPreviewUrl({ preview_url: null })).toBe(false);
  });

  it('allows release preview resolution only for deezer and itunes', () => {
    expect(canResolvePreviewSource('deezer')).toBe(true);
    expect(canResolvePreviewSource(' itunes ')).toBe(true);
    expect(canResolvePreviewSource('feeds')).toBe(false);
    expect(canResolvePreviewSource('musicbrainz')).toBe(false);
    expect(canResolvePreviewSource('')).toBe(false);
  });
});
