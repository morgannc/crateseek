<script lang="ts">
  import { onDestroy, untrack } from 'svelte';
  import { SvelteMap } from 'svelte/reactivity';
  import {
    resolveGenre,
    type GenreDto,
    type SearchFiltersDto,
    type SearchResultDto,
    type SearchTabDto,
  } from '../ipc';
  import { t } from '../i18n.svelte';
  import { formatBitrate, formatBytes, formatDuration, formatDateTime } from '../format';
  import { GenreQueue, matchesGenreFilter } from '../genre-queue';
  import { genreLabel, genreOptions } from '../genres';
  import { parseMinScore, scoreTooltip } from '../phase5';
  import type { TableAction, TableColumn, TableRow } from '../table';
  import VirtualTable from '../components/VirtualTable.svelte';

  let {
    searches,
    genres,
    prefill = '',
    active_id,
    busy,
    error,
    on_start,
    on_stop,
    on_select,
    on_download,
    on_browse,
  }: {
    searches: SearchTabDto[];
    genres: GenreDto[];
    prefill?: string;
    active_id: number | null;
    busy: boolean;
    error: string | null;
    on_start: (filters: SearchFiltersDto) => Promise<void>;
    on_stop: (id: number) => Promise<void>;
    on_select: (id: number) => void;
    on_download: (username: string, path: string, size: number) => Promise<void>;
    on_browse: (username: string) => Promise<void>;
  } = $props();

  let text = $state(untrack(() => prefill));
  $effect(() => { text = prefill; });
  let excluded = $state('');
  let format = $state('');
  let minBitrate = $state('');
  let minSize = $state('');
  let maxSize = $state('');
  let freeSlot = $state(false);
  let minScore = $state('');
  let genreFilter = $state('all');
  let formError = $state<string | null>(null);

  const resolvedGenres = new SvelteMap<string, string>();
  const genreQueue = new GenreQueue({
    resolve: resolveGenre,
    concurrency: 3,
    onResolved: (path, genre) => {
      resolvedGenres.set(path, genre);
    },
  });
  onDestroy(() => genreQueue.dispose());

  let activeTab = $derived(searches.find((tab) => tab.id === active_id) ?? searches[0] ?? null);
  let genreChoices = $derived(genreOptions(genres, t('genreUnknown')));

  let columns = $derived<TableColumn[]>([
    { label: t('colUser'), sortable: true, width: '10rem' },
    { label: t('colFile'), sortable: true, width: 'minmax(16rem, 2.4fr)' },
    { label: t('colGenre'), sortable: true, width: '8rem' },
    { label: t('colSize'), sortable: true, align: 'right', width: '7rem' },
    { label: t('colBitrate'), sortable: true, align: 'right', width: '7rem' },
    { label: t('colFormat'), sortable: true, width: '5.5rem' },
    { label: t('colDuration'), sortable: true, align: 'right', width: '6rem' },
    { label: t('colSlot'), sortable: true, width: '6rem' },
    { label: t('colScore'), sortable: true, align: 'right', width: '5rem' },
  ]);

  const SCORE_COLUMN = 8;

  let rows = $derived.by((): TableRow[] => {
    const tab = activeTab;
    if (!tab) return [];
    const unknown = t('genreUnknown');
    const result: TableRow[] = [];
    tab.results.forEach((item, index) => {
      const resolved = resolvedGenres.get(item.path);
      if (!matchesGenreFilter(resolved, genreFilter)) return;
      const titles: (string | null | undefined)[] = columns.map(() => undefined);
      titles[SCORE_COLUMN] = scoreTooltip(item.score, t);
      result.push({
        id: `${tab.id}-${item.username}-${item.path}-${index}`,
        cells: [
          item.username,
          item.path,
          genreLabel(resolved, genres, unknown),
          formatBytes(item.size),
          formatBitrate(item.bitrate),
          item.format ?? '—',
          formatDuration(item.duration),
          item.free_slot ? '✓' : '—',
          item.score.total,
        ],
        titles,
        raw: item,
      });
    });
    return result;
  });

  const INITIAL_BATCH = 24;

  function enqueueRows(list: TableRow[], limit = Infinity, prioritize = false): void {
    const paths: string[] = [];
    for (const row of list) {
      const item = row.raw as SearchResultDto | undefined;
      if (item?.path) paths.push(item.path);
      if (paths.length >= limit) break;
    }
    genreQueue.enqueue(paths, prioritize);
  }

  function onVisibleRows(visible: TableRow[]): void {
    enqueueRows(visible, Infinity, true);
  }

  $effect(() => {
    enqueueRows(rows, INITIAL_BATCH);
  });

  let actions = $derived<TableAction[]>([
    {
      label: t('download'),
      action: (row) => {
        const item = row.raw as SearchTabDto['results'][number] | undefined;
        if (item) void on_download(item.username, item.path, item.size);
      },
    },
    {
      label: t('browseUser'),
      action: (row) => {
        const item = row.raw as SearchTabDto['results'][number] | undefined;
        if (item) void on_browse(item.username);
      },
    },
  ]);

  function parseOptionalNumber(value: string): number | null {
    const trimmed = value.trim();
    if (!trimmed) return null;
    const parsed = Number(trimmed);
    return Number.isFinite(parsed) && parsed >= 0 ? parsed : null;
  }

  function optionalText(value: string): string | null {
    const trimmed = value.trim();
    return trimmed ? trimmed : null;
  }

  function toMegabytes(value: string): number | null {
    const parsed = parseOptionalNumber(value);
    return parsed === null ? null : Math.round(parsed * 1024 * 1024);
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (!text.trim()) return;
    const parsedScore = parseMinScore(minScore);
    if (!parsedScore.valid) {
      formError = t('searchMinScoreInvalid');
      return;
    }
    formError = null;
    await on_start({
      text: text.trim(),
      excluded_words: excluded
        .split(/[,;\n]/)
        .map((word) => word.trim())
        .filter(Boolean),
      format: optionalText(format),
      min_bitrate: parseOptionalNumber(minBitrate),
      min_size: toMegabytes(minSize),
      max_size: toMegabytes(maxSize),
      free_slot_only: freeSlot,
      min_score: parsedScore.value,
    });
  }
</script>

<section class="view">
  <header class="view-head">
    <div>
      <p class="eyebrow">{t('navSearch')}</p>
      <h1>{t('searchTitle')}</h1>
    </div>
    {#if activeTab}
      <div class="count-pill">{t('searchResultsCount', { count: activeTab.result_count })}</div>
    {/if}
  </header>

  <form class="search-form" onsubmit={submit}>
    <label class="field grow">
      <span>{t('searchText')}</span>
      <input
        type="search"
        bind:value={text}
        placeholder={t('searchTextPlaceholder')}
        autocomplete="off"
        required
      />
    </label>
    <label class="field">
      <span>{t('searchExcluded')}</span>
      <input type="text" bind:value={excluded} placeholder={t('searchExcludedPlaceholder')} />
    </label>
    <label class="field narrow">
      <span>{t('searchFormat')}</span>
      <input type="text" bind:value={format} placeholder={t('searchFormatPlaceholder')} />
    </label>
    <label class="field tiny">
      <span>{t('searchMinBitrate')}</span>
      <input type="number" min="0" bind:value={minBitrate} />
    </label>
    <label class="field tiny">
      <span>{t('searchMinSize')}</span>
      <input type="number" min="0" bind:value={minSize} />
    </label>
    <label class="field tiny">
      <span>{t('searchMaxSize')}</span>
      <input type="number" min="0" bind:value={maxSize} />
    </label>
    <label class="field tiny">
      <span>{t('searchMinScore')}</span>
      <input type="number" min="0" max="100" step="1" bind:value={minScore} />
    </label>
    <label class="check">
      <input type="checkbox" bind:checked={freeSlot} />
      <span>{t('searchFreeSlot')}</span>
    </label>
    <button class="primary" type="submit" disabled={busy} aria-busy={busy}>{t('searchSubmit')}</button>
  </form>

  {#if formError || error}
    <div class="banner error" role="alert">{formError ?? error}</div>
  {/if}

  <div class="tabs-row" role="tablist" aria-label={t('searchHistory')}>
    {#if searches.length === 0}
      <span class="muted small">{t('searchNoTabs')}</span>
    {:else}
      {#each searches as tab (tab.id)}
        <button
          type="button"
          role="tab"
          class={`search-tab${activeTab?.id === tab.id ? ' active' : ''}`}
          aria-selected={activeTab?.id === tab.id}
          onclick={() => on_select(tab.id)}
          title={formatDateTime(tab.created_at)}
        >
          <span class="tab-query">{tab.query || '—'}</span>
          <span class="tab-count">{tab.result_count}</span>
          {#if !tab.stopped}<span class="live-dot" aria-hidden="true"></span>{/if}
        </button>
      {/each}
    {/if}
    {#if activeTab && !activeTab.stopped}
      <button type="button" class="ghost danger-text" onclick={() => void on_stop(activeTab.id)}>
        {t('searchStop')}
      </button>
    {/if}
  </div>

  {#if activeTab?.truncated}
    <p class="notice" role="status">{t('searchTruncated', { count: activeTab.result_count })}</p>
  {/if}

  <div class="genre-bar">
    <label class="field">
      <span>{t('colGenre')}</span>
      <select bind:value={genreFilter}>
        <option value="all">{t('filterAll')}</option>
        {#each genreChoices as option (option.id)}
          <option value={option.id}>{option.label}</option>
        {/each}
      </select>
    </label>
  </div>

  <div class="table-panel">
    {#if !activeTab}
      <div class="table-state">
        <strong>{t('searchNoTabs')}</strong>
        <p>{t('searchNoTabsHint')}</p>
      </div>
    {:else}
      <VirtualTable
        {columns}
        {rows}
        {actions}
        label={t('searchTitle')}
        loading={busy}
        empty_title={activeTab.stopped ? t('searchHistoryEmpty') : t('searchNoResults')}
        empty_hint={activeTab.stopped ? '' : t('searchNoResultsHint')}
        on_visible_rows={onVisibleRows}
        on_activate={(row) => {
          const item = row.raw as SearchTabDto['results'][number] | undefined;
          if (item) void on_download(item.username, item.path, item.size);
        }}
      />
    {/if}
  </div>
</section>

<style>
  .search-form {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 0.7rem;
    padding: 0.9rem;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
  }
  .field { display: flex; flex-direction: column; gap: 0.3rem; min-width: 7rem; }
  .field.grow { flex: 2 1 18rem; }
  .field.narrow { width: 7rem; }
  .field.tiny { width: 6.2rem; }
  .field span {
    font: 600 0.65rem/1.2 var(--font-body);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--muted);
  }
  .check {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
    font-size: 0.8rem;
    color: var(--text);
    padding-bottom: 0.55rem;
    cursor: pointer;
  }
  .check input { accent-color: var(--accent); width: 0.95rem; height: 0.95rem; }
  .genre-bar { display: flex; align-items: flex-end; gap: 0.7rem; }
  .tabs-row {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    overflow-x: auto;
    padding-bottom: 0.15rem;
    min-height: 2.1rem;
  }
  .search-tab {
    appearance: none;
    border: 1px solid var(--line);
    background: var(--surface);
    color: var(--muted);
    border-radius: 999px;
    padding: 0.36rem 0.7rem;
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
    cursor: pointer;
    white-space: nowrap;
    font: 500 0.78rem/1.2 var(--font-body);
  }
  .search-tab:hover,
  .search-tab:focus-visible { border-color: var(--line-strong); color: var(--text); }
  .search-tab.active {
    border-color: var(--accent);
    color: var(--text);
    background: color-mix(in srgb, var(--accent) 12%, var(--surface));
  }
  .tab-count { font: 0.68rem/1 var(--font-mono); color: var(--muted); }
  .live-dot { width: 0.4rem; height: 0.4rem; border-radius: 50%; background: var(--ok); }
  .notice { margin: 0; font-size: 0.78rem; color: var(--accent-2); }
  .table-state {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 0.35rem;
    padding: 2rem;
    text-align: center;
    border: 1px dashed var(--line);
    border-radius: var(--radius);
    color: var(--muted);
    background: var(--surface);
  }
  .table-state strong { color: var(--text); font: 600 1rem/1.3 var(--font-display); }
  .table-state p { margin: 0; font-size: 0.85rem; }
</style>
