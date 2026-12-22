<script lang="ts">
  import { untrack } from 'svelte';
  import type { PlaylistDto } from '../ipc';
  import { t } from '../i18n.svelte';

  let {
    playlist,
    busy,
    on_rename,
    on_delete,
    on_play,
    on_export,
  }: {
    playlist: PlaylistDto;
    busy: boolean;
    on_rename: (name: string) => Promise<boolean>;
    on_delete: () => Promise<void>;
    on_play: () => void | Promise<void>;
    on_export: () => void | Promise<void>;
  } = $props();

  let renameName = $state(untrack(() => playlist.name));
  let syncedId = $state<number | null>(untrack(() => playlist.id));
  let deleteConfirm = $state(false);

  $effect(() => {
    const id = playlist.id;
    if (id !== syncedId) {
      syncedId = id;
      renameName = playlist.name;
      deleteConfirm = false;
    }
  });

  async function submitRename(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    const name = renameName.trim();
    if (!name || name === playlist.name) return;
    if (await on_rename(name)) renameName = name;
  }

  async function confirmDelete(): Promise<void> {
    deleteConfirm = false;
    await on_delete();
  }
</script>

<div class="selected-head">
  <form class="rename-form" onsubmit={submitRename}>
    <label class="field grow">
      <span>{t('playlistName')}</span>
      <input type="text" bind:value={renameName} />
    </label>
    <button
      type="submit"
      class="ghost"
      disabled={busy || !renameName.trim() || renameName.trim() === playlist.name}
    >{t('playlistSave')}</button>
  </form>
  <div class="head-actions">
    <button type="button" class="primary" disabled={busy} onclick={() => void on_play()}>
      {t('playlistPlay')}
    </button>
    <button type="button" class="ghost" disabled={busy} onclick={() => void on_export()}>
      {t('playlistExport')}
    </button>
    {#if deleteConfirm}
      <span class="confirm-text">{t('playlistDeletePrompt')}</span>
      <button
        type="button"
        class="ghost tiny danger-text"
        disabled={busy}
        onclick={() => void confirmDelete()}
      >{t('playlistDeleteConfirm')}</button>
      <button
        type="button"
        class="ghost tiny"
        disabled={busy}
        onclick={() => (deleteConfirm = false)}
      >{t('playlistDeleteCancel')}</button>
    {:else}
      <button
        type="button"
        class="ghost tiny danger-text"
        disabled={busy}
        onclick={() => (deleteConfirm = true)}
      >{t('playlistDelete')}</button>
    {/if}
  </div>
</div>

<style>
  .selected-head {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    padding: 0.65rem 0.8rem;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
  }
  .rename-form {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 0.45rem;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    min-width: 0;
  }
  .field.grow {
    flex: 1 1 12rem;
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
  .head-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.35rem;
  }
  .confirm-text {
    font-size: 0.76rem;
    color: var(--danger);
  }
</style>
