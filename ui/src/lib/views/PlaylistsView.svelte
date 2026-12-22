<script lang="ts">
  import { onMount } from 'svelte';
  import {
    addWishlistItem,
    deleteWishlistItem,
    listWishlist,
    translateError,
    type NewWishlistItemInput,
    type ShareFileDto,
    type SettingsView,
    type TransferDto,
    type WishlistItemDto,
  } from '../ipc';
  import { t } from '../i18n.svelte';
  import PlaylistPanel from '../components/PlaylistPanel.svelte';
  import WishlistPanel from '../components/WishlistPanel.svelte';

  let {
    settings,
    sharedFiles,
    transfers,
    on_search,
    revision = 0,
  }: {
    settings: SettingsView;
    sharedFiles: ShareFileDto[];
    transfers: TransferDto[];
    on_search: (query: string) => void;
    revision?: number;
  } = $props();

  let tab = $state<'playlists' | 'wishlist'>('playlists');
  let wishlist = $state<WishlistItemDto[]>([]);
  let wishlistLoading = $state(true);
  let wishlistError = $state<string | null>(null);
  let wishlistBusy = $state(false);
  let loaded = $state(false);
  let lastTransfers: TransferDto[] | null = null;
  let lastRevision = -1;

  async function loadWishlist(showLoading = false): Promise<void> {
    if (showLoading) wishlistLoading = true;
    wishlistError = null;
    try {
      wishlist = await listWishlist();
    } catch (error) {
      wishlistError = `${t('wishlistLoadError')} ${translateError(error)}`;
    } finally {
      wishlistLoading = false;
    }
  }

  onMount(() => {
    const initialTransfers = transfers;
    const initialRevision = revision;
    void (async () => {
      await loadWishlist(true);
      lastTransfers = initialTransfers;
      lastRevision = initialRevision;
      loaded = true;
    })();
  });

  $effect(() => {
    const currentTransfers = transfers;
    const currentRevision = revision;
    if (!loaded) return;
    if (currentTransfers === lastTransfers && currentRevision === lastRevision) return;
    lastTransfers = currentTransfers;
    lastRevision = currentRevision;
    void loadWishlist();
  });

  async function handleAddWishlist(input: NewWishlistItemInput): Promise<boolean> {
    wishlistError = null;
    wishlistBusy = true;
    try {
      const added = await addWishlistItem(input);
      wishlist = [added, ...wishlist];
      return true;
    } catch (error) {
      wishlistError = `${t('wishlistAddFailed')} ${translateError(error)}`;
      return false;
    } finally {
      wishlistBusy = false;
    }
  }

  async function handleDeleteWishlist(id: number): Promise<void> {
    wishlistError = null;
    wishlistBusy = true;
    try {
      const removed = await deleteWishlistItem(id);
      if (!removed) {
        wishlistError = t('wishlistDeleteFailed');
        return;
      }
      wishlist = wishlist.filter((item) => item.id !== id);
    } catch (error) {
      wishlistError = `${t('wishlistDeleteFailed')} ${translateError(error)}`;
    } finally {
      wishlistBusy = false;
    }
  }
</script>

<section class="view">
  <header class="view-head">
    <div>
      <p class="eyebrow">{t('navPlaylists')}</p>
      <h1>{tab === 'playlists' ? t('playlistsTitle') : t('wishlistTitle')}</h1>
    </div>
    <div class="tabs" role="group" aria-label={t('playlistsTitle')}>
      <button
        type="button"
        class={`tab ${tab === 'playlists' ? 'active' : ''}`}
        aria-pressed={tab === 'playlists'}
        onclick={() => (tab = 'playlists')}
      >{t('playlistsTabPlaylists')}</button>
      <button
        type="button"
        class={`tab ${tab === 'wishlist' ? 'active' : ''}`}
        aria-pressed={tab === 'wishlist'}
        onclick={() => (tab = 'wishlist')}
      >{t('playlistsTabWishlist')}</button>
    </div>
  </header>

  <div class="tab-panel" hidden={tab !== 'playlists'}>
    <PlaylistPanel {settings} {sharedFiles} {transfers} />
  </div>
  <div class="tab-panel" hidden={tab !== 'wishlist'}>
    <WishlistPanel
      items={wishlist}
      loading={wishlistLoading}
      error={wishlistError}
      busy={wishlistBusy}
      on_add={handleAddWishlist}
      on_delete={handleDeleteWishlist}
      {on_search}
      on_retry={() => void loadWishlist(true)}
    />
  </div>
</section>

<style>
  .tabs {
    display: flex;
    gap: 0.3rem;
    flex: none;
  }
  .tab {
    background: transparent;
    border: 1px solid var(--line);
    color: var(--muted);
    padding: 0.45rem 0.85rem;
    font-size: 0.8rem;
  }
  .tab:hover {
    color: var(--text);
  }
  .tab.active {
    color: var(--text);
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 12%, var(--surface));
  }
  .tab-panel {
    flex: 1;
    min-height: 0;
    min-width: 0;
    display: flex;
  }
  .tab-panel[hidden] {
    display: none;
  }
</style>
