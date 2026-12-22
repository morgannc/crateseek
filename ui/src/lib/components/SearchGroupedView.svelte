<script lang="ts">
  import { untrack } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import type { SearchResultDto } from '../ipc';
  import { t } from '../i18n.svelte';
  import { formatBitrate, formatDuration } from '../format';
  import { scoreTooltip } from '../phase5';
  import { setExpanded, toggleExpanded, type UserGroup } from '../group-search';
  import { splitSearchPath } from '../search-path';

  let {
    groups,
    tab_id,
    busy,
    empty_title,
    empty_hint,
    on_download,
    on_browse,
    on_add_wishlist,
  }: {
    groups: UserGroup[];
    tab_id: number;
    busy: boolean;
    empty_title: string;
    empty_hint: string;
    on_download: (item: SearchResultDto) => void;
    on_browse: (item: SearchResultDto) => void;
    on_add_wishlist: (item: SearchResultDto) => void;
  } = $props();

  const expanded = new SvelteSet<string>();
  let lastTab = untrack(() => tab_id);

  $effect(() => {
    const current = tab_id;
    if (current !== lastTab) {
      lastTab = current;
      expanded.clear();
    }
  });

  function controlAll(open: boolean): void {
    setExpanded(
      expanded,
      groups.map((group) => group.username),
      open,
    );
  }
</script>

<div class="grouped-view" role="region" aria-label={t('searchGroupedRegion')}>
  <div class="grouped-toolbar">
    <button
      type="button"
      class="ghost"
      disabled={groups.length === 0}
      onclick={() => controlAll(true)}
    >
      {t('searchGroupExpandAll')}
    </button>
    <button
      type="button"
      class="ghost"
      disabled={groups.length === 0}
      onclick={() => controlAll(false)}
    >
      {t('searchGroupCollapseAll')}
    </button>
  </div>

  {#if busy}
    <div class="grouped-state" aria-live="polite" aria-busy="true">
      <span class="grouped-pulse" aria-hidden="true"></span>
      <span>{t('searchStarting')}</span>
    </div>
  {:else if groups.length === 0}
    <div class="grouped-state empty">
      <strong>{empty_title}</strong>
      {#if empty_hint}<p>{empty_hint}</p>{/if}
    </div>
  {:else}
    <ul class="group-list">
      {#each groups as group, index (group.username)}
        {const open = $derived(expanded.has(group.username))}
        {const itemsId = $derived(`search-group-${tab_id}-${index}`)}
        <li class="user-group">
          <button
            type="button"
            class="group-head"
            aria-expanded={open}
            aria-controls={itemsId}
            aria-label={t('searchGroupToggle', { username: group.username, count: group.count })}
            title={open ? t('searchGroupCollapse') : t('searchGroupExpand')}
            onclick={() => toggleExpanded(expanded, group.username)}
          >
            <span class="chevron" aria-hidden="true">{open ? '▾' : '▸'}</span>
            <span class="group-name">{group.username}</span>
            <span class="group-count">
              {t('searchGroupResultCount', { count: group.count })}
            </span>
          </button>
          <div id={itemsId} class="group-items-wrap">
            {#if open}
              <ul class="group-items">
                {#each group.rows as row (row.id)}
                  {const item = $derived(row.raw as SearchResultDto)}
                  {const parts = $derived(splitSearchPath(item.path))}
                  <li class="group-item">
                    <div class="item-main">
                      <span class="item-path" title={item.path}>
                        {#if parts.folder}
                          <span class="item-folder">{parts.folder}</span>
                        {/if}
                        <span class="item-file">{parts.file}</span>
                      </span>
                      <span class="item-meta">{item.format ?? '—'}</span>
                      <span class="item-meta">{formatBitrate(item.bitrate)}</span>
                      <span class="item-meta">{formatDuration(item.duration)}</span>
                      <span
                        class="item-score"
                        title={scoreTooltip(item.score, t)}
                        aria-label={`${t('searchGroupScore')} ${item.score.total}`}
                      >
                        {item.score.total}
                      </span>
                    </div>
                    <div class="item-actions" role="group" aria-label={t('searchGroupActions')}>
                      <button type="button" class="action" onclick={() => on_download(item)}>
                        {t('download')}
                      </button>
                      <button type="button" class="action" onclick={() => on_browse(item)}>
                        {t('browseUser')}
                      </button>
                      <button type="button" class="action" onclick={() => on_add_wishlist(item)}>
                        {t('searchAddWishlist')}
                      </button>
                    </div>
                  </li>
                {/each}
              </ul>
            {/if}
          </div>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .grouped-view {
    height: 100%;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 0.55rem;
    padding: 0.65rem;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
    overflow: hidden;
  }
  .grouped-toolbar {
    display: flex;
    justify-content: flex-end;
    gap: 0.4rem;
    flex-wrap: wrap;
  }
  .grouped-toolbar button:disabled { opacity: 0.45; cursor: default; }
  .grouped-state {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 0.4rem;
    padding: 2rem;
    text-align: center;
    border: 1px dashed var(--line);
    border-radius: var(--radius);
    color: var(--muted);
  }
  .grouped-state strong { color: var(--text); font: 600 0.98rem/1.3 var(--font-display); }
  .grouped-state p { margin: 0; max-width: 32rem; font-size: 0.85rem; }
  .grouped-pulse {
    width: 0.5rem;
    height: 0.5rem;
    border-radius: 999px;
    background: var(--accent);
    animation: grouped-pulse 1s ease-in-out infinite;
  }
  @keyframes grouped-pulse {
    0%, 100% { opacity: 0.35; transform: scale(0.85); }
    50% { opacity: 1; transform: scale(1); }
  }
  .group-list {
    flex: 1 1 auto;
    list-style: none;
    margin: 0;
    padding: 0;
    overflow-y: auto;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
  }
  .group-list > li,
  .user-group {
    flex: 0 0 auto;
  }
  .user-group {
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
    background: var(--surface-2);
    overflow: hidden;
  }
  .group-head {
    appearance: none;
    border: 0;
    background: transparent;
    color: var(--text);
    width: 100%;
    min-height: 2.25rem;
    display: flex;
    align-items: center;
    gap: 0.55rem;
    padding: 0.55rem 0.7rem;
    cursor: pointer;
    text-align: left;
    font: 600 0.86rem/1.2 var(--font-body);
  }
  .group-head:hover,
  .group-head:focus-visible {
    background: var(--row-hover);
    outline: none;
    box-shadow: inset 2px 0 0 var(--accent);
  }
  .chevron { color: var(--accent); width: 0.8rem; flex: none; }
  .group-name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .group-count {
    font: 0.7rem/1 var(--font-mono);
    color: var(--muted);
    border: 1px solid var(--line);
    border-radius: 999px;
    padding: 0.25rem 0.5rem;
    flex: none;
  }
  .group-items {
    list-style: none;
    margin: 0;
    padding: 0.15rem 0 0.35rem;
    border-top: 1px solid var(--line);
    background: var(--surface);
  }
  .group-item {
    display: flex;
    align-items: center;
    gap: 0.65rem;
    padding: 0.4rem 0.7rem 0.4rem 1.55rem;
    border-bottom: 1px solid color-mix(in srgb, var(--line) 55%, transparent);
  }
  .group-item:last-child { border-bottom: 0; }
  .item-main {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 0.6rem;
    font-size: 0.8rem;
  }
  .item-path {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: baseline;
    gap: 0.35rem;
    overflow: hidden;
    white-space: nowrap;
    color: var(--text);
  }
  .item-folder {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--muted);
  }
  .item-file {
    flex: none;
    max-width: 70%;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .item-meta {
    color: var(--muted);
    font: 0.72rem/1.2 var(--font-mono);
    white-space: nowrap;
  }
  .item-score {
    min-width: 2rem;
    text-align: right;
    font: 600 0.78rem/1 var(--font-mono);
    color: var(--accent-2);
    cursor: help;
  }
  .item-actions { display: flex; gap: 0.3rem; flex: none; }
  .action {
    appearance: none;
    border: 1px solid var(--line);
    background: var(--surface);
    color: var(--text);
    border-radius: var(--radius-sm);
    padding: 0.28rem 0.5rem;
    font: 500 0.72rem/1.2 var(--font-body);
    cursor: pointer;
    white-space: nowrap;
  }
  .action:hover,
  .action:focus-visible { border-color: var(--accent); color: var(--accent); }
</style>
