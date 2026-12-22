<script lang="ts">
  import type { PlaylistDto } from '../ipc';
  import { t } from '../i18n.svelte';

  let {
    playlists,
    selectedId,
    busy,
    on_select,
    on_create,
  }: {
    playlists: PlaylistDto[];
    selectedId: number | null;
    busy: boolean;
    on_select: (playlist: PlaylistDto) => void;
    on_create: (name: string) => Promise<boolean>;
  } = $props();

  let newName = $state('');

  async function submit(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    const name = newName.trim();
    if (!name) return;
    if (await on_create(name)) newName = '';
  }
</script>

<aside class="side">
  <form class="create-form" onsubmit={submit}>
    <label class="field">
      <span>{t('playlistNewName')}</span>
      <input type="text" bind:value={newName} placeholder={t('playlistNewName')} />
    </label>
    <button type="submit" class="primary" disabled={busy || !newName.trim()}>
      {t('playlistCreate')}
    </button>
  </form>
  {#if playlists.length === 0}
    <div class="state compact">
      <strong>{t('playlistsEmpty')}</strong>
      <p>{t('playlistsEmptyHint')}</p>
    </div>
  {:else}
    <ul class="playlist-list">
      {#each playlists as item (item.id)}
        <li>
          <button
            type="button"
            class={`playlist-choice ${item.id === selectedId ? 'active' : ''}`}
            aria-pressed={item.id === selectedId}
            onclick={() => on_select(item)}
          >
            <span>{item.name}</span>
            <span class="count">{item.items.length}</span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</aside>

<style>
  .side {
    min-height: 0;
    min-width: 0;
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: 0.65rem;
  }
  .create-form {
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    padding: 0.65rem;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    min-width: 0;
  }
  .field span {
    font: 600 0.62rem/1.2 var(--font-body);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--muted);
  }
  .field input {
    width: 100%;
  }
  .playlist-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
  }
  .playlist-choice {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
    padding: 0.5rem 0.6rem;
    border: 1px solid var(--line);
    background: var(--surface);
    color: var(--text);
    text-align: left;
    font-size: 0.82rem;
  }
  .playlist-choice span:first-child {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .playlist-choice.active {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 12%, var(--surface));
  }
  .count {
    font: 0.68rem/1 var(--font-mono);
    color: var(--muted);
  }
  .state.compact {
    min-height: 6rem;
    padding: 0.9rem;
  }
  .state {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 0.4rem;
    text-align: center;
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
  @media (max-width: 760px) {
    .side {
      overflow: visible;
    }
  }
</style>
