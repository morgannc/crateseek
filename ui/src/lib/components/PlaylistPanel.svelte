<script lang="ts">
  import { onMount } from 'svelte';
  import {
    addPlaylistLocalFile,
    createPlaylist,
    deletePlaylist,
    exportPlaylistM3u8,
    listPlaylists,
    playerPlayPlaylist,
    removePlaylistItem,
    renamePlaylist,
    reorderPlaylistItems,
    translateError,
    type PlaylistDto,
    type ShareFileDto,
    type SettingsView,
    type TransferDto,
  } from '../ipc';
  import { t } from '../i18n.svelte';
  import { moveItemIds, type MoveDirection } from '../phase4';
  import PlaylistAddForm from './PlaylistAddForm.svelte';
  import PlaylistHeader from './PlaylistHeader.svelte';
  import PlaylistItemList from './PlaylistItemList.svelte';
  import PlaylistSidebar from './PlaylistSidebar.svelte';

  let {
    settings,
    sharedFiles,
    transfers,
  }: {
    settings: SettingsView;
    sharedFiles: ShareFileDto[];
    transfers: TransferDto[];
  } = $props();

  let playlists = $state<PlaylistDto[]>([]);
  let loading = $state(true);
  let loadError = $state<string | null>(null);
  let selectedId = $state<number | null>(null);
  let busy = $state(false);
  let actionError = $state<string | null>(null);
  let notice = $state<string | null>(null);

  let selected = $derived(playlists.find((item) => item.id === selectedId) ?? null);

  async function load(): Promise<void> {
    loading = true;
    loadError = null;
    try {
      const loaded = await listPlaylists();
      playlists = loaded;
      if (selectedId === null || !loaded.some((item) => item.id === selectedId)) {
        selectedId = loaded[0]?.id ?? null;
      }
    } catch (error) {
      loadError = translateError(error);
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void load();
  });

  function replacePlaylist(updated: PlaylistDto): void {
    playlists = playlists.map((item) => (item.id === updated.id ? updated : item));
  }

  function selectPlaylist(item: PlaylistDto): void {
    selectedId = item.id;
    actionError = null;
    notice = null;
  }

  async function createPlaylistByName(rawName: string): Promise<boolean> {
    const name = rawName.trim();
    if (!name) return false;
    actionError = null;
    notice = null;
    busy = true;
    try {
      const created = await createPlaylist(name);
      playlists = [...playlists, created];
      selectedId = created.id;
      return true;
    } catch (error) {
      actionError = `${t('playlistCreateFailed')} ${translateError(error)}`;
      return false;
    } finally {
      busy = false;
    }
  }

  async function renameSelected(rawName: string): Promise<boolean> {
    if (!selected) return false;
    const name = rawName.trim();
    if (!name || name === selected.name) return false;
    actionError = null;
    notice = null;
    busy = true;
    try {
      const updated = await renamePlaylist(selected.id, name);
      replacePlaylist(updated);
      return true;
    } catch (error) {
      actionError = `${t('playlistRenameFailed')} ${translateError(error)}`;
      return false;
    } finally {
      busy = false;
    }
  }

  async function removePlaylist(): Promise<void> {
    if (!selected) return;
    const id = selected.id;
    actionError = null;
    notice = null;
    busy = true;
    try {
      const removed = await deletePlaylist(id);
      if (!removed) {
        actionError = t('playlistDeleteFailed');
        return;
      }
      playlists = playlists.filter((item) => item.id !== id);
      const next = playlists[0] ?? null;
      selectedId = next?.id ?? null;
    } catch (error) {
      actionError = `${t('playlistDeleteFailed')} ${translateError(error)}`;
    } finally {
      busy = false;
    }
  }

  async function addLocal(
    path: string,
    title?: string | null,
    artist?: string | null,
  ): Promise<boolean> {
    if (!selected) return false;
    const cleanPath = path.trim();
    actionError = null;
    notice = null;
    if (!cleanPath) {
      actionError = t('playlistPathRequired');
      return false;
    }
    const playlistId = selected.id;
    busy = true;
    try {
      const item = await addPlaylistLocalFile(
        playlistId,
        cleanPath,
        title ?? undefined,
        artist ?? undefined,
      );
      const current = playlists.find((entry) => entry.id === playlistId);
      if (current) replacePlaylist({ ...current, items: [...current.items, item] });
      return true;
    } catch (error) {
      actionError = `${t('playlistAddFailed')} ${translateError(error)}`;
      return false;
    } finally {
      busy = false;
    }
  }

  async function removeItem(itemId: number): Promise<void> {
    if (!selected) return;
    const playlistId = selected.id;
    actionError = null;
    notice = null;
    busy = true;
    try {
      const removed = await removePlaylistItem(playlistId, itemId);
      if (!removed) {
        actionError = t('playlistRemoveFailed');
        return;
      }
      const current = playlists.find((entry) => entry.id === playlistId);
      if (current) {
        replacePlaylist({ ...current, items: current.items.filter((item) => item.id !== itemId) });
      }
    } catch (error) {
      actionError = `${t('playlistRemoveFailed')} ${translateError(error)}`;
    } finally {
      busy = false;
    }
  }

  async function moveItem(index: number, direction: MoveDirection): Promise<void> {
    if (!selected) return;
    const playlistId = selected.id;
    const ids = moveItemIds(selected.items, index, direction);
    const unchanged =
      ids.length === selected.items.length &&
      ids.every((id, position) => id === selected.items[position]?.id);
    if (unchanged) return;
    actionError = null;
    notice = null;
    busy = true;
    try {
      const updated = await reorderPlaylistItems(playlistId, ids);
      replacePlaylist(updated);
    } catch (error) {
      actionError = `${t('playlistReorderFailed')} ${translateError(error)}`;
    } finally {
      busy = false;
    }
  }

  async function play(): Promise<void> {
    if (!selected) return;
    actionError = null;
    notice = null;
    busy = true;
    try {
      await playerPlayPlaylist(selected.id);
      notice = t('playlistPlaying');
    } catch (error) {
      actionError = `${t('playlistPlayFailed')} ${translateError(error)}`;
    } finally {
      busy = false;
    }
  }

  async function exportM3u8(): Promise<void> {
    if (!selected) return;
    actionError = null;
    notice = null;
    busy = true;
    try {
      const path = await exportPlaylistM3u8(selected.id, settings.download_dir);
      notice = t('playlistExported', { path });
    } catch (error) {
      actionError = `${t('playlistExportFailed')} ${translateError(error)}`;
    } finally {
      busy = false;
    }
  }
</script>

<section class="panel">
  {#if loading && playlists.length === 0}
    <div class="state" aria-live="polite">
      <span class="pulse" aria-hidden="true"></span>
      <span>{t('playlistLoading')}</span>
    </div>
  {:else if loadError && playlists.length === 0}
    <div class="state" role="alert">
      <strong>{t('playlistLoadError')}</strong>
      <p>{loadError}</p>
      <button type="button" class="ghost" onclick={() => void load()}>{t('retry')}</button>
    </div>
  {:else}
    <div class="layout">
      <PlaylistSidebar
        {playlists}
        {selectedId}
        {busy}
        on_select={selectPlaylist}
        on_create={createPlaylistByName}
      />

      <div class="main">
        {#if !selected}
          <div class="state">
            <strong>{t('playlistSelectHint')}</strong>
          </div>
        {:else}
          <PlaylistHeader
            playlist={selected}
            {busy}
            on_rename={renameSelected}
            on_delete={removePlaylist}
            on_play={play}
            on_export={exportM3u8}
          />

          {#if loadError}
            <div class="banner error" role="alert">{t('playlistLoadError')} {loadError}</div>
          {/if}
          {#if actionError}
            <div class="banner error" role="alert">{actionError}</div>
          {/if}
          {#if notice}
            <div class="banner ok" role="status">{notice}</div>
          {/if}

          <PlaylistAddForm {sharedFiles} {transfers} {busy} on_add={addLocal} />
          <PlaylistItemList
            items={selected.items}
            {busy}
            on_move={(index, direction) => void moveItem(index, direction)}
            on_remove={(itemId) => void removeItem(itemId)}
          />
        {/if}
      </div>
    </div>
  {/if}
</section>

<style>
  .panel {
    flex: 1;
    min-height: 0;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .layout {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(13rem, 17rem) minmax(0, 1fr);
    gap: 0.75rem;
  }
  .main {
    min-height: 0;
    min-width: 0;
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: 0.65rem;
  }
  .state {
    flex: 1;
    min-height: 10rem;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 0.4rem;
    text-align: center;
    padding: 1.5rem;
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
  .pulse {
    width: 0.55rem;
    height: 0.55rem;
    border-radius: 50%;
    background: var(--accent);
  }
  @media (max-width: 760px) {
    .layout {
      grid-template-columns: 1fr;
    }
  }
</style>
