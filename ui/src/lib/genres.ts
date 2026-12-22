import type { GenreDto } from './ipc';

export const UNKNOWN_GENRE = 'unknown';

export function canonicalGenre(value: string | null | undefined): string {
  const trimmed = value?.trim().toLowerCase() ?? '';
  return trimmed === '' ? UNKNOWN_GENRE : trimmed;
}

export function genreLabel(
  id: string | null | undefined,
  genres: readonly GenreDto[],
  unknownLabel: string,
): string {
  const canonical = canonicalGenre(id);
  if (canonical !== UNKNOWN_GENRE) {
    const match = genres.find((genre) => canonicalGenre(genre.id) === canonical);
    if (match) return match.label;
  }
  return unknownLabel;
}

export interface GenreOption {
  id: string;
  label: string;
}

export function genreOptions(genres: readonly GenreDto[], unknownLabel: string): GenreOption[] {
  const options: GenreOption[] = [];
  const seen = new Set<string>();
  for (const genre of genres) {
    const id = canonicalGenre(genre.id);
    if (seen.has(id)) continue;
    seen.add(id);
    options.push({ id, label: id === UNKNOWN_GENRE ? unknownLabel : genre.label });
  }
  if (!seen.has(UNKNOWN_GENRE)) {
    options.push({ id: UNKNOWN_GENRE, label: unknownLabel });
  }
  return options;
}
