import { describe, expect, it } from 'vitest';
import {
  filterSearchRows,
  groupByUser,
  matchesSearchFilters,
  setExpanded,
  toggleExpanded,
} from './group-search';
import type { SearchFiltersDto, SearchResultDto } from './ipc';
import type { TableRow } from './table';

function result(overrides: Partial<SearchResultDto> = {}): SearchResultDto {
  return {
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
    ...overrides,
  };
}

function row(id: string, item: SearchResultDto): TableRow {
  return { id, cells: [item.username, item.path], raw: item };
}

function filters(overrides: Partial<SearchFiltersDto> = {}): SearchFiltersDto {
  return {
    text: '',
    excluded_words: [],
    format: null,
    min_bitrate: null,
    min_size: null,
    max_size: null,
    free_slot_only: false,
    min_score: null,
    ...overrides,
  };
}

describe('groupByUser', () => {
  it('groups rows by user with counts while keeping row order', () => {
    const rows = [
      row('1', result({ username: 'bob', path: 'b/1.flac' })),
      row('2', result({ username: 'alice', path: 'a/1.flac' })),
      row('3', result({ username: 'bob', path: 'b/2.flac' })),
    ];
    const groups = groupByUser(rows);
    expect(groups.map((group) => group.username)).toEqual(['alice', 'bob']);
    expect(groups.map((group) => group.count)).toEqual([1, 2]);
    expect(groups[1].rows.map((item) => item.id)).toEqual(['1', '3']);
  });

  it('sorts groups case-insensitively', () => {
    const rows = [
      row('1', result({ username: 'zoe' })),
      row('2', result({ username: 'Alice' })),
      row('3', result({ username: 'bob' })),
    ];
    expect(groupByUser(rows).map((group) => group.username)).toEqual(['Alice', 'bob', 'zoe']);
  });

  it('returns no groups for empty input', () => {
    expect(groupByUser([])).toEqual([]);
  });
});

describe('search filters', () => {
  const base = result();

  it('matches text, excluded words, format, bitrate, size, slot and score', () => {
    expect(matchesSearchFilters(base, filters({ text: 'blue green' }))).toBe(true);
    expect(matchesSearchFilters(base, filters({ text: 'blue remix' }))).toBe(false);
    expect(matchesSearchFilters(base, filters({ text: 'blue -green' }))).toBe(false);
    expect(matchesSearchFilters(base, filters({ excluded_words: ['live'] }))).toBe(true);
    expect(matchesSearchFilters(base, filters({ excluded_words: ['miles'] }))).toBe(false);
    expect(matchesSearchFilters(base, filters({ format: 'FLAC' }))).toBe(true);
    expect(matchesSearchFilters(base, filters({ format: 'mp3' }))).toBe(false);
    expect(matchesSearchFilters(base, filters({ min_bitrate: 900 }))).toBe(true);
    expect(matchesSearchFilters(base, filters({ min_bitrate: 1000 }))).toBe(false);
    expect(matchesSearchFilters(base, filters({ min_size: base.size }))).toBe(true);
    expect(matchesSearchFilters(base, filters({ max_size: base.size - 1 }))).toBe(false);
    expect(matchesSearchFilters(base, filters({ free_slot_only: true }))).toBe(true);
    expect(
      matchesSearchFilters({ ...base, free_slot: false }, filters({ free_slot_only: true })),
    ).toBe(false);
    expect(matchesSearchFilters(base, filters({ min_score: 92 }))).toBe(true);
    expect(matchesSearchFilters(base, filters({ min_score: 93 }))).toBe(false);
  });

  it('filters rows before grouping so groups only contain matching results', () => {
    const rows = [
      row('1', result({ username: 'alice', path: 'Music/One.flac', bitrate: 900 })),
      row('2', result({ username: 'alice', path: 'Music/Two.mp3', format: 'mp3', bitrate: 320 })),
      row('3', result({ username: 'bob', path: 'Music/Three.mp3', format: 'mp3', bitrate: 320 })),
      row('4', result({ username: 'carol', path: 'Music/Four.flac', bitrate: 1000 })),
    ];
    const filtered = filterSearchRows(rows, filters({ format: 'flac', min_bitrate: 900 }));
    const groups = groupByUser(filtered);
    expect(groups.map((group) => group.username)).toEqual(['alice', 'carol']);
    expect(groups.every((group) => group.count === 1)).toBe(true);
    expect(filterSearchRows(rows, null).map((item) => item.id)).toEqual(['1', '2', '3', '4']);
  });
});

describe('expansion helpers', () => {
  it('toggles, expands all and collapses all usernames', () => {
    const expanded = new Set<string>();
    toggleExpanded(expanded, 'alice');
    expect([...expanded]).toEqual(['alice']);
    toggleExpanded(expanded, 'alice');
    expect(expanded.size).toBe(0);
    setExpanded(expanded, ['alice', 'bob'], true);
    expect([...expanded]).toEqual(['alice', 'bob']);
    setExpanded(expanded, ['alice', 'bob'], false);
    expect(expanded.size).toBe(0);
  });
});
