import { describe, expect, it } from 'vitest';
import type { ReleaseDto } from './ipc';
import {
  distinctSources,
  filterReleases,
  parseReleaseDate,
  periodCutoff,
  type NewsFilters,
} from './news';

function release(overrides: Partial<ReleaseDto> = {}): ReleaseDto {
  return {
    id: 'r1',
    title: 'Title',
    artist: 'Artist',
    label: null,
    release_date: null,
    genre: null,
    source: 'deezer',
    cover: null,
    store_url: null,
    preview_url: null,
    search_query: 'Artist Title',
    ...overrides,
  };
}

const ALL: NewsFilters = { genre: 'all', source: 'all', period: 'all' };
const NOW = new Date('2026-12-22T15:30:00Z');

describe('periodCutoff', () => {
  it('returns null for all and unknown periods', () => {
    expect(periodCutoff('all', NOW)).toBeNull();
    expect(periodCutoff('nope', NOW)).toBeNull();
  });

  it('subtracts days from the UTC day start', () => {
    expect(periodCutoff('7d', NOW)?.toISOString()).toBe('2026-12-15T00:00:00.000Z');
    expect(periodCutoff('30d', NOW)?.toISOString()).toBe('2026-11-22T00:00:00.000Z');
    expect(periodCutoff('90d', NOW)?.toISOString()).toBe('2026-09-23T00:00:00.000Z');
    expect(periodCutoff('365d', NOW)?.toISOString()).toBe('2025-12-22T00:00:00.000Z');
  });
});

describe('parseReleaseDate', () => {
  it('parses valid ISO dates and rejects bad input', () => {
    expect(parseReleaseDate('2026-12-22')?.toISOString()).toBe('2026-12-22T00:00:00.000Z');
    expect(parseReleaseDate(null)).toBeNull();
    expect(parseReleaseDate('')).toBeNull();
    expect(parseReleaseDate('22/12/2026')).toBeNull();
    expect(parseReleaseDate('2026-02-30')).toBeNull();
  });
});

describe('filterReleases', () => {
  it('returns an empty array for empty input', () => {
    expect(filterReleases([], ALL, NOW)).toEqual([]);
  });

  it('keeps stable order and includes missing dates for all', () => {
    const input = [
      release({ id: 'a', release_date: null }),
      release({ id: 'b', release_date: 'garbage' }),
      release({ id: 'c', release_date: '2020-01-01' }),
    ];
    expect(filterReleases(input, ALL, NOW).map((item) => item.id)).toEqual(['a', 'b', 'c']);
  });

  it('includes the boundary date and excludes older or invalid dates', () => {
    const input = [
      release({ id: 'boundary', release_date: '2026-12-15' }),
      release({ id: 'old', release_date: '2026-12-14' }),
      release({ id: 'missing', release_date: null }),
      release({ id: 'bad', release_date: '2026-13-40' }),
    ];
    const filters = { ...ALL, period: '7d' };
    expect(filterReleases(input, filters, NOW).map((item) => item.id)).toEqual(['boundary']);
  });

  it('matches canonical genre ids and treats null as unknown', () => {
    const input = [
      release({ id: 'house', genre: 'House' }),
      release({ id: 'null', genre: null }),
      release({ id: 'empty', genre: '  ' }),
      release({ id: 'techno', genre: 'techno' }),
    ];
    expect(
      filterReleases(input, { ...ALL, genre: 'house' }, NOW).map((item) => item.id),
    ).toEqual(['house']);
    expect(
      filterReleases(input, { ...ALL, genre: 'unknown' }, NOW).map((item) => item.id),
    ).toEqual(['null', 'empty']);
  });

  it('matches source exactly and combines all filters', () => {
    const input = [
      release({ id: 'match', genre: 'house', source: 'deezer', release_date: '2026-12-10' }),
      release({ id: 'wrong-source', genre: 'house', source: 'itunes', release_date: '2026-12-10' }),
      release({ id: 'wrong-genre', genre: 'techno', source: 'deezer', release_date: '2026-12-10' }),
      release({ id: 'old', genre: 'house', source: 'deezer', release_date: '2026-01-01' }),
      release({ id: 'case', genre: 'house', source: 'Deezer', release_date: '2026-12-10' }),
    ];
    const filters: NewsFilters = { genre: 'house', source: 'deezer', period: '30d' };
    expect(filterReleases(input, filters, NOW).map((item) => item.id)).toEqual(['match']);
  });

  it('lists distinct sources sorted', () => {
    expect(
      distinctSources([
        release({ id: 'a', source: 'itunes' }),
        release({ id: 'b', source: 'deezer' }),
        release({ id: 'c', source: 'itunes' }),
        release({ id: 'd', source: '' }),
      ]),
    ).toEqual(['deezer', 'itunes']);
  });
});
