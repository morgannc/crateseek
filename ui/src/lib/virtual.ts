export interface VirtualWindow {
  start: number;
  end: number;
  topPadding: number;
  bottomPadding: number;
  totalHeight: number;
}

export function computeVirtualWindow(
  totalRows: number,
  rowHeight: number,
  scrollTop: number,
  viewportHeight: number,
  overscan = 8,
): VirtualWindow {
  const total = Math.max(0, Math.floor(totalRows));
  const height = Math.max(1, rowHeight);
  const totalHeight = total * height;
  const visible = Math.max(1, Math.ceil(Math.max(0, viewportHeight) / height));
  const first = Math.min(total, Math.max(0, Math.floor(Math.max(0, scrollTop) / height) - overscan));
  const last = Math.min(total, first + visible + overscan * 2);
  return {
    start: first,
    end: last,
    topPadding: first * height,
    bottomPadding: Math.max(0, (total - last) * height),
    totalHeight,
  };
}

export type CellValue = string | number | boolean | null;

export function compareCells(a: CellValue, b: CellValue): number {
  if (a === b) return 0;
  if (a === null) return 1;
  if (b === null) return -1;
  if (typeof a === 'number' && typeof b === 'number') return a - b;
  return String(a).localeCompare(String(b), undefined, { numeric: true, sensitivity: 'base' });
}

export function sortRows<T extends { cells: CellValue[] }>(
  rows: T[],
  columnIndex: number,
  ascending: boolean,
): T[] {
  const sorted = [...rows];
  sorted.sort((left, right) => {
    const result = compareCells(left.cells[columnIndex] ?? null, right.cells[columnIndex] ?? null);
    return ascending ? result : -result;
  });
  return sorted;
}

export type MenuNavigationKey = 'ArrowDown' | 'ArrowUp' | 'Home' | 'End';

export function menuFocusIndex(
  disabled: readonly boolean[],
  current: number,
  key: MenuNavigationKey,
): number {
  const enabled: number[] = [];
  disabled.forEach((isDisabled, index) => {
    if (!isDisabled) enabled.push(index);
  });
  if (enabled.length === 0) return -1;
  if (key === 'Home') return enabled[0];
  if (key === 'End') return enabled[enabled.length - 1];
  if (current < 0 || !enabled.includes(current)) {
    return key === 'ArrowDown' ? enabled[0] : enabled[enabled.length - 1];
  }
  const position = enabled.indexOf(current);
  const step = key === 'ArrowDown' ? 1 : -1;
  return enabled[(position + step + enabled.length) % enabled.length];
}
