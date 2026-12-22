import { describe, expect, it } from 'vitest';
import { en, type TranslationKey } from './i18n.messages';
import {
  formatBpm,
  formatConfidence,
  formatKey,
  formatSource,
  parseBpm,
  parseKey,
  parseMinScore,
  scoreTooltip,
  type Translate,
} from './phase5';
import { sortRows } from './virtual';
import type { QualityScoreDto } from './ipc';

const translate: Translate = (key: TranslationKey, vars) => {
  let text: string = en[key];
  if (vars) {
    for (const [name, value] of Object.entries(vars)) {
      text = text.replaceAll(`{${name}}`, String(value));
    }
  }
  return text;
};

const score: QualityScoreDto = {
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
};

describe('scoreTooltip', () => {
  it('lists the heuristic disclaimer and every component', () => {
    const tooltip = scoreTooltip(score, translate);
    expect(tooltip).toContain('does not prove a file is genuine lossless');
    expect(tooltip).toContain('Format/bitrate: 50/50');
    expect(tooltip).toContain('Consistency: 15/15');
    expect(tooltip).toContain('Availability: 27/35');
    expect(tooltip).toContain('free slot 15, queue 7, upload speed 5');
    expect(tooltip).not.toContain('Warning:');
  });

  it('uses the maximum values carried by the score', () => {
    const tooltip = scoreTooltip(
      {
        ...score,
        max_format_bitrate: 60,
        max_consistency: 20,
        max_availability: 40,
      },
      translate,
    );
    expect(tooltip).toContain('Format/bitrate: 50/60');
    expect(tooltip).toContain('Consistency: 15/20');
    expect(tooltip).toContain('Availability: 27/40');
  });

  it('adds the warning when the score is inconsistent', () => {
    const tooltip = scoreTooltip(
      { ...score, consistency: 0, inconsistent: true, warning: 'size mismatch' },
      translate,
    );
    expect(tooltip).toContain('Consistency: 0/15');
    expect(tooltip).toContain('Warning: size mismatch');
  });

  it('falls back to a generic warning when none is provided', () => {
    const tooltip = scoreTooltip({ ...score, inconsistent: true, warning: null }, translate);
    expect(tooltip).toContain('Warning: File consistency looks suspicious.');
  });
});

describe('analysis formatting', () => {
  it('formats BPM values and handles missing data', () => {
    expect(formatBpm(128)).toBe('128');
    expect(formatBpm(128.04)).toBe('128');
    expect(formatBpm(128.46)).toBe('128.5');
    expect(formatBpm(null)).toBe('—');
    expect(formatBpm(0)).toBe('—');
    expect(formatBpm(Number.NaN)).toBe('—');
  });

  it('formats musical keys with Camelot notation', () => {
    expect(formatKey('C major', '8B')).toBe('C major (8B)');
    expect(formatKey('A minor', null)).toBe('A minor');
    expect(formatKey(null, '8A')).toBe('8A');
    expect(formatKey(null, null)).toBe('—');
    expect(formatKey('  ', '  ')).toBe('—');
  });

  it('formats sources and confidence as percentages', () => {
    expect(formatSource('analysis')).toBe('analysis');
    expect(formatSource('  ')).toBe('—');
    expect(formatSource(null)).toBe('—');
    expect(formatConfidence(0.8)).toBe('80%');
    expect(formatConfidence(1.2)).toBe('100%');
    expect(formatConfidence(-0.2)).toBe('0%');
    expect(formatConfidence(null)).toBe('—');
  });
});

describe('input validation', () => {
  it('parses optional min score within 0..100', () => {
    expect(parseMinScore('')).toEqual({ value: null, valid: true });
    expect(parseMinScore('0')).toEqual({ value: 0, valid: true });
    expect(parseMinScore('100')).toEqual({ value: 100, valid: true });
    expect(parseMinScore(' 60 ')).toEqual({ value: 60, valid: true });
    expect(parseMinScore('-1')).toEqual({ value: null, valid: false });
    expect(parseMinScore('101')).toEqual({ value: null, valid: false });
    expect(parseMinScore('50.5')).toEqual({ value: null, valid: false });
    expect(parseMinScore('abc')).toEqual({ value: null, valid: false });
  });

  it('parses optional BPM within 20..400', () => {
    expect(parseBpm('')).toEqual({ value: null, valid: true });
    expect(parseBpm('20')).toEqual({ value: 20, valid: true });
    expect(parseBpm('400')).toEqual({ value: 400, valid: true });
    expect(parseBpm('128.5')).toEqual({ value: 128.5, valid: true });
    expect(parseBpm('19.9')).toEqual({ value: null, valid: false });
    expect(parseBpm('400.1')).toEqual({ value: null, valid: false });
    expect(parseBpm('abc')).toEqual({ value: null, valid: false });
  });

  it('parses optional nonempty keys', () => {
    expect(parseKey('')).toEqual({ value: null, valid: true });
    expect(parseKey('   ')).toEqual({ value: null, valid: true });
    expect(parseKey(' C major ')).toEqual({ value: 'C major', valid: true });
    expect(parseKey('8B')).toEqual({ value: '8B', valid: true });
    expect(parseKey('A'.repeat(65))).toEqual({ value: null, valid: false });
    expect(parseKey('bad\u0007key')).toEqual({ value: null, valid: false });
  });
});

describe('score sorting', () => {
  it('sorts numeric score cells numerically', () => {
    const rows = [
      { id: 'mid', cells: [42] },
      { id: 'low', cells: [9] },
      { id: 'high', cells: [95] },
    ];
    expect(sortRows(rows, 0, true).map((row) => row.id)).toEqual(['low', 'mid', 'high']);
    expect(sortRows(rows, 0, false).map((row) => row.id)).toEqual(['high', 'mid', 'low']);
  });
});
