import { describe, expect, it } from 'vitest';
import { GenreQueue, matchesGenreFilter } from './genre-queue';

function flush(): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, 0));
}

describe('matchesGenreFilter', () => {
  it('shows everything without a filter', () => {
    expect(matchesGenreFilter(undefined, 'all')).toBe(true);
    expect(matchesGenreFilter('house', 'all')).toBe(true);
  });

  it('keeps unresolved rows visible for every genre filter', () => {
    expect(matchesGenreFilter(undefined, 'house')).toBe(true);
    expect(matchesGenreFilter(undefined, 'unknown')).toBe(true);
  });

  it('matches resolved genres and rejects non-matches', () => {
    expect(matchesGenreFilter('house', 'house')).toBe(true);
    expect(matchesGenreFilter('house', 'House')).toBe(true);
    expect(matchesGenreFilter('house', 'techno')).toBe(false);
    expect(matchesGenreFilter('unknown', 'unknown')).toBe(true);
    expect(matchesGenreFilter('house', 'unknown')).toBe(false);
  });
});

describe('GenreQueue', () => {
  it('dedupes paths, bounds concurrency and caches results', async () => {
    const calls: string[] = [];
    const pending = new Map<string, (value: string) => void>();
    const queue = new GenreQueue({
      concurrency: 2,
      resolve: (path) => {
        calls.push(path);
        return new Promise<string>((resolve) => {
          pending.set(path, resolve);
        });
      },
    });

    queue.enqueue(['a', 'b', 'a', 'a']);
    expect(calls).toEqual(['a', 'b']);
    queue.enqueue(['a', 'b', 'c']);
    expect(calls).toEqual(['a', 'b']);

    pending.get('a')?.('House');
    pending.get('b')?.('techno');
    await flush();
    expect(calls).toEqual(['a', 'b', 'c']);
    expect(queue.get('a')).toBe('house');
    expect(queue.get('b')).toBe('techno');

    queue.enqueue(['a', 'b', 'c']);
    pending.get('c')?.('unknown');
    await flush();
    expect(calls).toEqual(['a', 'b', 'c']);
    expect(queue.get('c')).toBe('unknown');

    queue.enqueue(['a', 'c']);
    await flush();
    expect(calls).toEqual(['a', 'b', 'c']);
  });

  it('prioritizes visible paths ahead of pending ones', async () => {
    const calls: string[] = [];
    const pending = new Map<string, (value: string) => void>();
    const queue = new GenreQueue({
      concurrency: 1,
      resolve: (path) => {
        calls.push(path);
        return new Promise<string>((resolve) => {
          pending.set(path, resolve);
        });
      },
    });

    queue.enqueue(['row1', 'row2']);
    queue.enqueue(['visible'], true);
    expect(calls).toEqual(['row1']);
    pending.get('row1')?.('house');
    await flush();
    expect(calls).toEqual(['row1', 'visible']);
    pending.get('visible')?.('house');
    await flush();
    expect(calls).toEqual(['row1', 'visible', 'row2']);
    pending.get('row2')?.('house');
    await flush();
  });

  it('marks resolver failures as unknown and never retries them', async () => {
    let calls = 0;
    const queue = new GenreQueue({
      resolve: async () => {
        calls += 1;
        throw new Error('providers down');
      },
    });
    queue.enqueue(['broken']);
    await flush();
    expect(queue.get('broken')).toBe('unknown');
    queue.enqueue(['broken']);
    await flush();
    expect(calls).toBe(1);
  });
});
