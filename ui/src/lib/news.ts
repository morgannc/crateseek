import type { ReleaseDto } from './ipc';
import { canonicalGenre } from './genres';

export interface NewsFilters {
  genre: string;
  source: string;
  period: string;
}

const ALL = 'all';
const DAY_MS = 86_400_000;
const PERIOD_DAYS: Record<string, number> = {
  '7d': 7,
  '30d': 30,
  '90d': 90,
  '365d': 365,
};

export function parseReleaseDate(value: string | null | undefined): Date | null {
  if (!value) return null;
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(value.trim());
  if (!match) return null;
  const year = Number(match[1]);
  const month = Number(match[2]);
  const day = Number(match[3]);
  const date = new Date(Date.UTC(year, month - 1, day));
  if (
    date.getUTCFullYear() !== year ||
    date.getUTCMonth() !== month - 1 ||
    date.getUTCDate() !== day
  ) {
    return null;
  }
  return date;
}

export function periodCutoff(period: string, now: Date): Date | null {
  const days = PERIOD_DAYS[period];
  if (days === undefined) return null;
  const today = Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate());
  return new Date(today - days * DAY_MS);
}

export function filterReleases(
  releases: readonly ReleaseDto[],
  filters: NewsFilters,
  now: Date = new Date(),
): ReleaseDto[] {
  const genre = filters.genre && filters.genre !== ALL ? canonicalGenre(filters.genre) : null;
  const source = filters.source && filters.source !== ALL ? filters.source : null;
  const cutoff = periodCutoff(filters.period, now);
  return releases.filter((release) => {
    if (genre !== null && canonicalGenre(release.genre) !== genre) return false;
    if (source !== null && release.source !== source) return false;
    if (cutoff !== null) {
      const date = parseReleaseDate(release.release_date);
      if (!date || date.getTime() < cutoff.getTime()) return false;
    }
    return true;
  });
}

export function distinctSources(releases: readonly ReleaseDto[]): string[] {
  const sources = new Set<string>();
  for (const release of releases) {
    if (release.source) sources.add(release.source);
  }
  return [...sources].sort((left, right) => left.localeCompare(right));
}
