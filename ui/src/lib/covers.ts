import { fetchCoverImage, type CoverImageDto, type CoverRefDto } from './ipc';

const cache = new Map<string, Promise<CoverImageDto | null>>();

export function coverKey(ref: CoverRefDto): string {
  return `${ref.provider}\u0000${ref.release_id}`;
}

export function isCoverDataUrl(value: string): boolean {
  return /^data:image\//i.test(value);
}

export function loadCover(ref: CoverRefDto): Promise<CoverImageDto | null> {
  const key = coverKey(ref);
  let pending = cache.get(key);
  if (!pending) {
    pending = fetchCoverImage(ref.provider, ref.release_id).catch(() => null);
    cache.set(key, pending);
  }
  return pending;
}

export function clearCoverCache(): void {
  cache.clear();
}
