import { describe, expect, it } from 'vitest';
import { compareCells, computeVirtualWindow, menuFocusIndex, sortRows } from './virtual';
import { formatBytes, formatDuration, progressPercent } from './format';

describe('virtual window', () => {
  it('renders a small slice of ten thousand rows', () => {
    const window = computeVirtualWindow(10_000, 36, 72_000, 720);
    expect(window.totalHeight).toBe(360_000);
    expect(window.start).toBe(1992);
    expect(window.end - window.start).toBeLessThan(60);
    expect(window.topPadding + window.bottomPadding + (window.end - window.start) * 36).toBe(360_000);
  });

  it('clamps scroll past the end and handles empty lists', () => {
    const end = computeVirtualWindow(5, 30, 9999, 300);
    expect(end.start).toBe(5);
    expect(end.end).toBe(5);
    const empty = computeVirtualWindow(0, 30, 0, 300);
    expect(empty.totalHeight).toBe(0);
    expect(empty.start).toBe(0);
    expect(empty.end).toBe(0);
  });
});

describe('sorting and formatting', () => {
  it('sorts numbers and strings numerically', () => {
    expect(compareCells(2, 10)).toBeLessThan(0);
    expect(compareCells('track2', 'track10')).toBeLessThan(0);
    const rows = [
      { id: 'a', cells: ['b', 2] },
      { id: 'b', cells: ['a', 10] },
    ];
    expect(sortRows(rows, 1, true).map((row) => row.id)).toEqual(['a', 'b']);
    expect(sortRows(rows, 0, false).map((row) => row.id)).toEqual(['a', 'b']);
  });

  it('formats sizes, durations and progress', () => {
    expect(formatBytes(1_048_576)).toBe('1.00 MB');
    expect(formatDuration(3661)).toBe('1:01:01');
    expect(progressPercent(50, 200)).toBe(25);
    expect(progressPercent(0, 0)).toBe(0);
  });
});

describe('menu keyboard navigation', () => {
  it('focuses and cycles enabled items while skipping disabled ones', () => {
    const disabled = [true, false, false, false];
    expect(menuFocusIndex(disabled, -1, 'ArrowDown')).toBe(1);
    expect(menuFocusIndex(disabled, 1, 'ArrowDown')).toBe(2);
    expect(menuFocusIndex(disabled, 3, 'ArrowDown')).toBe(1);
    expect(menuFocusIndex(disabled, 1, 'ArrowUp')).toBe(3);
  });

  it('supports Home, End, enabled-only lists and all-disabled menus', () => {
    const disabled = [false, true, false];
    expect(menuFocusIndex(disabled, 0, 'End')).toBe(2);
    expect(menuFocusIndex(disabled, 2, 'Home')).toBe(0);
    expect(menuFocusIndex([false, true, false], -1, 'ArrowUp')).toBe(2);
    expect(menuFocusIndex([true, true], 0, 'ArrowDown')).toBe(-1);
  });
});
