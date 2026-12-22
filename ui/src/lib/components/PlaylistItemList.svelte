<script lang="ts">
  import type { PlaylistItemDto } from '../ipc';
  import { t } from '../i18n.svelte';
  import { canMoveItem, formatDurationMs, type MoveDirection } from '../phase4';

  let {
    items,
    busy,
    on_move,
    on_remove,
  }: {
    items: PlaylistItemDto[];
    busy: boolean;
    on_move: (index: number, direction: MoveDirection) => void;
    on_remove: (itemId: number) => void;
  } = $props();
</script>

{#if items.length === 0}
  <div class="state">
    <strong>{t('playlistEmptyItems')}</strong>
    <p>{t('playlistEmptyItemsHint')}</p>
  </div>
{:else}
  <ol class="items">
    {#each items as item, index (item.id)}
      <li class="item">
        <div class="item-info">
          <strong>{item.title || t('playlistUnknownTitle')}</strong>
          <span class="artist">{item.artist ?? '—'}</span>
          <span class="duration">{formatDurationMs(item.duration_ms)}</span>
        </div>
        <div class="item-actions">
          <button
            type="button"
            class="ghost tiny"
            aria-label={`${t('playlistMoveUp')}: ${item.title}`}
            title={t('playlistMoveUp')}
            disabled={busy || !canMoveItem(index, items.length, 'up')}
            onclick={() => on_move(index, 'up')}
          >↑</button>
          <button
            type="button"
            class="ghost tiny"
            aria-label={`${t('playlistMoveDown')}: ${item.title}`}
            title={t('playlistMoveDown')}
            disabled={busy || !canMoveItem(index, items.length, 'down')}
            onclick={() => on_move(index, 'down')}
          >↓</button>
          <button
            type="button"
            class="ghost tiny danger-text"
            disabled={busy}
            onclick={() => on_remove(item.id)}
          >{t('playlistRemove')}</button>
        </div>
      </li>
    {/each}
  </ol>
{/if}

<style>
  .state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 0.35rem;
    text-align: center;
    min-height: 8rem;
    padding: 1.4rem;
    border: 1px dashed var(--line);
    border-radius: var(--radius);
    background: var(--surface);
    color: var(--muted);
  }
  .state strong {
    color: var(--text);
    font: 600 0.95rem/1.3 var(--font-display);
  }
  .state p {
    margin: 0;
    font-size: 0.78rem;
  }
  .items {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
  }
  .item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.6rem;
    padding: 0.55rem 0.65rem;
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
    background: var(--surface);
  }
  .item-info {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0.25rem 0.55rem;
    min-width: 0;
  }
  .item-info strong {
    font-size: 0.84rem;
    overflow-wrap: anywhere;
  }
  .artist {
    font-size: 0.76rem;
    color: var(--accent-2);
    overflow-wrap: anywhere;
  }
  .duration {
    font: 0.7rem/1 var(--font-mono);
    color: var(--muted);
  }
  .item-actions {
    display: flex;
    flex: none;
    gap: 0.25rem;
  }
  @media (max-width: 640px) {
    .item {
      flex-direction: column;
      align-items: stretch;
    }
  }
</style>
