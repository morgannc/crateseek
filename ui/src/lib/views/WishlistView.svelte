<script lang="ts">
  import { onMount } from 'svelte';
  import {
    addWishlistItem,
    deleteWishlistItem,
    listWishlist,
    translateError,
    type NewWishlistItemInput,
    type TransferDto,
    type WishlistItemDto,
  } from '../ipc';
  import { t } from '../i18n.svelte';
  import WishlistPanel from '../components/WishlistPanel.svelte';

  let {
    transfers,
    on_search,
  }: {
    transfers: TransferDto[];
    on_search: (query: string) => void;
  } = $props();

  let wishlist = $state<WishlistItemDto[]>([]);
  let wishlistLoading = $state(true);
  let wishlistError = $state<string | null>(null);
  let wishlistBusy = $state(false);
  let loaded = $state(false);
  let lastCompletedKey: string | null = null;

  let completedKey = $derived(
    transfers
      .filter((transfer) => transfer.direction === 'download' && transfer.state === 'completed')
      .map((transfer) => transfer.id)
      .sort((a, b) => a - b)
      .join(','),
  );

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
    const initialKey = completedKey;
    void (async () => {
      await loadWishlist(true);
      lastCompletedKey = initialKey;
      loaded = true;
    })();
  });

  $effect(() => {
    const key = completedKey;
    if (!loaded || key === lastCompletedKey) return;
    lastCompletedKey = key;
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
      <p class="eyebrow">{t('navWishlist')}</p>
      <h1>{t('wishlistTitle')}</h1>
    </div>
  </header>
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
</section>
