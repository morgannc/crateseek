import type { SearchFiltersDto, SearchResultDto } from './ipc';
import type { TableRow } from './table';

export interface UserGroup<TRow extends TableRow = TableRow> {
  username: string;
  rows: TRow[];
  count: number;
}

function resultOf(row: TableRow): SearchResultDto | undefined {
  return row.raw as SearchResultDto | undefined;
}

function usernameOf(row: TableRow): string {
  return resultOf(row)?.username ?? '';
}

function extensionOf(path: string): string {
  const name = path.split(/[\\/]/).pop() ?? '';
  const dot = name.lastIndexOf('.');
  return dot > 0 ? name.slice(dot + 1).toLowerCase() : '';
}

function termsOf(filters: SearchFiltersDto): { excluded: string[]; required: string[] } {
  const excluded = filters.excluded_words
    .flatMap((word) => word.split(/\s+/))
    .map((word) => word.trim().replace(/^-+/, '').toLowerCase())
    .filter(Boolean);
  const required: string[] = [];
  for (const term of filters.text.split(/\s+/)) {
    if (!term) continue;
    if (term.startsWith('-')) {
      const word = term.replace(/^-+/, '').replace(/^\*+/, '').toLowerCase();
      if (word) excluded.push(word);
      continue;
    }
    const word = term.replace(/^\*+|\*+$/g, '').toLowerCase();
    if (word) required.push(word);
  }
  return { excluded, required };
}

export function matchesSearchFilters(item: SearchResultDto, filters: SearchFiltersDto): boolean {
  if (filters.free_slot_only && !item.free_slot) return false;
  const lowerPath = item.path.toLowerCase();
  const terms = termsOf(filters);
  if (terms.excluded.some((word) => lowerPath.includes(word))) return false;
  if (terms.required.some((word) => !lowerPath.includes(word))) return false;
  if (filters.format) {
    const wanted = filters.format.trim().replace(/^\.+/, '').toLowerCase();
    if (wanted) {
      const extension = extensionOf(item.path);
      const format = (item.format ?? '').replace(/^\.+/, '').toLowerCase();
      if (extension !== wanted && format !== wanted) return false;
    }
  }
  if (filters.min_bitrate !== null) {
    if (item.bitrate === null || item.bitrate < filters.min_bitrate) return false;
  }
  if (filters.min_size !== null && item.size < filters.min_size) return false;
  if (filters.max_size !== null && item.size > filters.max_size) return false;
  if (filters.min_score !== null && item.score.total < filters.min_score) return false;
  return true;
}

export function filterSearchRows<TRow extends TableRow>(
  rows: readonly TRow[],
  filters: SearchFiltersDto | null | undefined,
): TRow[] {
  if (!filters) return [...rows];
  return rows.filter((row) => {
    const item = resultOf(row);
    return !item || matchesSearchFilters(item, filters);
  });
}

export function groupByUser<TRow extends TableRow>(rows: readonly TRow[]): UserGroup<TRow>[] {
  const groups = new Map<string, TRow[]>();
  for (const row of rows) {
    const username = usernameOf(row);
    const existing = groups.get(username);
    if (existing) existing.push(row);
    else groups.set(username, [row]);
  }
  return [...groups.entries()]
    .map(([username, items]) => ({ username, rows: items, count: items.length }))
    .sort((left, right) => {
      const folded = left.username
        .toLowerCase()
        .localeCompare(right.username.toLowerCase());
      return folded || left.username.localeCompare(right.username);
    });
}

export function toggleExpanded(expanded: Set<string>, username: string): void {
  if (expanded.has(username)) expanded.delete(username);
  else expanded.add(username);
}

export function setExpanded(
  expanded: Set<string>,
  usernames: Iterable<string>,
  open: boolean,
): void {
  for (const username of usernames) {
    if (open) expanded.add(username);
    else expanded.delete(username);
  }
}
