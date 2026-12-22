<script lang="ts">
  import { onDestroy } from 'svelte';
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
  import { scoreTooltip } from '../phase5';
  import { filterSearchRows, groupByUser } from '../group-search';
  import { splitSearchPath } from '../search-path';
  import type { TableAction, TableColumn, TableRow } from '../table';
  import VirtualTable from '../components/VirtualTable.svelte';
  import SearchForm from '../components/SearchForm.svelte';
  import SearchGroupedView from '../components/SearchGroupedView.svelte';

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
    on_add_wishlist,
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
    on_add_wishlist: (path: string) => Promise<void>;
  } = $props();

  let genreFilter = $state('all');
  let viewMode = $state<'flat' | 'grouped'>('flat');
  let selectedId = $state<string | null>(null);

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
    { label: t('colFolder'), sortable: true, width: 'minmax(8rem, 1.2fr)' },
    { label: t('colFile'), sortable: true, width: 'minmax(10rem, 1.5fr)' },
    { label: t('colGenre'), sortable: true, width: '8rem' },
    { label: t('colSize'), sortable: true, align: 'right', width: '7rem' },
    { label: t('colBitrate'), sortable: true, align: 'right', width: '7rem' },
    { label: t('colFormat'), sortable: true, width: '5.5rem' },
    { label: t('colDuration'), sortable: true, align: 'right', width: '6rem' },
    { label: t('colSlot'), sortable: true, width: '6rem' },
    { label: t('colScore'), sortable: true, align: 'right', width: '5rem' },
  ]);

  const SCORE_COLUMN = 9;

  let rows = $derived.by((): TableRow[] => {
    const tab = activeTab;
    if (!tab) return [];
    const unknown = t('genreUnknown');
    const result: TableRow[] = [];
    tab.results.forEach((item, index) => {
      const resolved = resolvedGenres.get(item.path);
      if (!matchesGenreFilter(resolved, genreFilter)) return;
      const { folder, file } = splitSearchPath(item.path);
      const titles: (string | null | undefined)[] = columns.map(() => undefined);
      titles[1] = folder || undefined;
      titles[2] = item.path;
      titles[SCORE_COLUMN] = scoreTooltip(item.score, t);
      result.push({
        id: `${tab.id}-${item.username}-${item.path}-${index}`,
        cells: [
          item.username,
          folder,
          file,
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

  let filteredRows = $derived(filterSearchRows(rows, activeTab?.filters ?? null));
  let groups = $derived(groupByUser(filteredRows));
  let selectedItem = $derived(
    (filteredRows.find((row) => row.id === selectedId)?.raw as SearchResultDto | undefined) ?? null,
  );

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
    enqueueRows(filteredRows, INITIAL_BATCH);
  });

  function downloadResult(item: SearchResultDto): void {
    void on_download(item.username, item.path, item.size);
  }

  function browseResult(item: SearchResultDto): void {
    void on_browse(item.username);
  }

  function addWishlistResult(item: SearchResultDto): void {
    void on_add_wishlist(item.path);
  }

  let actions = $derived<TableAction[]>([
    {
      label: t('download'),
      action: (row) => {
        const item = row.raw as SearchResultDto | undefined;
        if (item) downloadResult(item);
      },
    },
    {
      label: t('browseUser'),
      action: (row) => {
        const item = row.raw as SearchResultDto | undefined;
        if (item) browseResult(item);
      },
    },
    {
      label: t('searchAddWishlist'),
      action: (row) => {
        const item = row.raw as SearchResultDto | undefined;
        if (item) addWishlistResult(item);
      },
    },
  ]);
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

  <SearchForm {prefill} {busy} {error} {on_start} />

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
    <div class="view-toggle" role="group" aria-label={t('searchViewMode')}>
      <button
        type="button"
        class={viewMode === 'flat' ? 'active' : ''}
        aria-pressed={viewMode === 'flat'}
        onclick={() => (viewMode = 'flat')}
      >
        {t('searchViewFlat')}
      </button>
      <button
        type="button"
        class={viewMode === 'grouped' ? 'active' : ''}
        aria-pressed={viewMode === 'grouped'}
        onclick={() => (viewMode = 'grouped')}
      >
        {t('searchViewGrouped')}
      </button>
    </div>
  </div>

  {#if selectedItem}
    <div class="selection-bar">
      <span class="selected-name" title={selectedItem.path}>
        {splitSearchPath(selectedItem.path).file}
      </span>
      <button type="button" class="ghost" onclick={() => addWishlistResult(selectedItem)}>
        {t('searchAddWishlist')}
      </button>
    </div>
  {/if}

  <div class="table-panel">
    {#if !activeTab}
      <div class="table-state">
        <strong>{t('searchNoTabs')}</strong>
        <p>{t('searchNoTabsHint')}</p>
      </div>
    {:else if viewMode === 'flat'}
      <VirtualTable
        {columns}
        rows={filteredRows}
        {actions}
        selected_id={selectedId}
        on_select={(row) => (selectedId = row.id)}
        label={t('searchTitle')}
        loading={busy}
        empty_title={activeTab.stopped ? t('searchHistoryEmpty') : t('searchNoResults')}
        empty_hint={activeTab.stopped ? '' : t('searchNoResultsHint')}
        on_visible_rows={onVisibleRows}
        on_activate={(row) => {
          const item = row.raw as SearchResultDto | undefined;
          if (item) downloadResult(item);
        }}
      />
    {:else}
      <SearchGroupedView
        {groups}
        tab_id={activeTab.id}
        {busy}
        empty_title={activeTab.stopped ? t('searchHistoryEmpty') : t('searchNoResults')}
        empty_hint={activeTab.stopped ? '' : t('searchNoResultsHint')}
        on_download={downloadResult}
        on_browse={browseResult}
        on_add_wishlist={addWishlistResult}
      />
    {/if}
  </div>
</section>

<style>
  .field { display: flex; flex-direction: column; gap: 0.3rem; min-width: 7rem; }
  .field span {
    font: 600 0.65rem/1.2 var(--font-body);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--muted);
  }
  .genre-bar { display: flex; align-items: flex-end; gap: 0.7rem; flex-wrap: wrap; }
  .selection-bar { display: flex; align-items: center; gap: 0.6rem; min-width: 0; }
  .selected-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 0.8rem;
    color: var(--muted);
  }
  .view-toggle {
    display: inline-flex;
    border: 1px solid var(--line);
    border-radius: 999px;
    background: var(--surface);
    padding: 0.15rem;
    gap: 0.15rem;
  }
  .view-toggle button {
    appearance: none;
    border: 0;
    background: transparent;
    color: var(--muted);
    border-radius: 999px;
    padding: 0.4rem 0.75rem;
    font: 500 0.78rem/1.2 var(--font-body);
    cursor: pointer;
    white-space: nowrap;
  }
  .view-toggle button:hover,
  .view-toggle button:focus-visible { color: var(--text); }
  .view-toggle button:focus-visible { outline: 2px solid var(--accent); outline-offset: 1px; }
  .view-toggle button.active {
    background: color-mix(in srgb, var(--accent) 16%, var(--surface));
    color: var(--text);
    box-shadow: inset 0 0 0 1px var(--accent);
  }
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
