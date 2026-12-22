import { describe, expect, it } from 'vitest';
import { formatSpeed } from './format';

describe('formatSpeed', () => {
  it('formats bytes and binary units per second', () => {
    expect(formatSpeed(512)).toBe('512 B/s');
    expect(formatSpeed(1536)).toBe('1.50 KB/s');
    expect(formatSpeed(2.5 * 1024 * 1024)).toBe('2.50 MB/s');
    expect(formatSpeed(3 * 1024 * 1024 * 1024)).toBe('3.00 GB/s');
  });

  it('returns a dash for invalid or zero values', () => {
    expect(formatSpeed(0)).toBe('—');
    expect(formatSpeed(-5)).toBe('—');
    expect(formatSpeed(Number.NaN)).toBe('—');
    expect(formatSpeed(Number.POSITIVE_INFINITY)).toBe('—');
    expect(formatSpeed(null)).toBe('—');
    expect(formatSpeed(undefined)).toBe('—');
  });
});
