import { canonicalGenre, UNKNOWN_GENRE } from './genres';

export interface GenreQueueOptions {
  resolve: (path: string) => Promise<string>;
  concurrency?: number;
  onResolved?: (path: string, genre: string) => void;
}

export class GenreQueue {
  private readonly cache = new Map<string, string>();
  private readonly pending: string[] = [];
  private readonly queued = new Set<string>();
  private readonly active = new Set<string>();
  private readonly concurrency: number;
  private readonly resolvePath: (path: string) => Promise<string>;
  private readonly onResolved?: (path: string, genre: string) => void;
  private disposed = false;

  constructor(options: GenreQueueOptions) {
    this.concurrency = Math.max(1, Math.floor(options.concurrency ?? 3));
    this.resolvePath = options.resolve;
    this.onResolved = options.onResolved;
  }

  get(path: string): string | undefined {
    return this.cache.get(path);
  }

  enqueue(paths: readonly string[], prioritize = false): void {
    if (this.disposed) return;
    const fresh: string[] = [];
    for (const path of paths) {
      if (!path || this.cache.has(path) || this.queued.has(path) || this.active.has(path)) continue;
      this.queued.add(path);
      fresh.push(path);
    }
    if (fresh.length === 0) return;
    if (prioritize) this.pending.unshift(...fresh);
    else this.pending.push(...fresh);
    this.pump();
  }

  dispose(): void {
    this.disposed = true;
    this.pending.length = 0;
    this.queued.clear();
  }

  private pump(): void {
    while (!this.disposed && this.active.size < this.concurrency && this.pending.length > 0) {
      const path = this.pending.shift();
      if (path === undefined) break;
      this.queued.delete(path);
      if (this.cache.has(path) || this.active.has(path)) continue;
      this.active.add(path);
      void this.run(path);
    }
  }

  private async run(path: string): Promise<void> {
    let genre = UNKNOWN_GENRE;
    try {
      genre = canonicalGenre(await this.resolvePath(path));
    } catch {
      genre = UNKNOWN_GENRE;
    }
    this.active.delete(path);
    if (this.disposed) return;
    this.cache.set(path, genre);
    this.onResolved?.(path, genre);
    this.pump();
  }
}

export function matchesGenreFilter(resolved: string | undefined, filter: string): boolean {
  const target = filter.trim().toLowerCase();
  if (!target || target === 'all') return true;
  if (resolved === undefined) return true;
  return canonicalGenre(resolved) === canonicalGenre(target);
}
