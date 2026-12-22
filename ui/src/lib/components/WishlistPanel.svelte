<script lang="ts">
  import type { NewWishlistItemInput, WishlistItemDto } from '../ipc';
  import { t, type TranslationKey } from '../i18n.svelte';
  import { optionalText, wishlistSearchQuery } from '../phase4';
  import CoverThumb from './CoverThumb.svelte';

  let {
    items,
    loading,
    error,
    busy,
    on_add,
    on_delete,
    on_search,
    on_retry,
  }: {
    items: WishlistItemDto[];
    loading: boolean;
    error: string | null;
    busy: boolean;
    on_add: (input: NewWishlistItemInput) => Promise<boolean>;
    on_delete: (id: number) => Promise<void>;
    on_search: (query: string) => void;
    on_retry: () => void;
  } = $props();

  let artist = $state('');
  let title = $state('');
  let coverProvider = $state('');
  let coverReleaseId = $state('');
  let note = $state('');
  let formError = $state<TranslationKey | null>(null);
  let formErrorText = $derived(formError ? t(formError) : null);

  async function submit(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    formError = null;
    const cleanArtist = artist.trim();
    const cleanTitle = title.trim();
    if (!cleanArtist || !cleanTitle) {
      formError = 'wishlistRequired';
      return;
    }
    const ok = await on_add({
      artist: cleanArtist,
      title: cleanTitle,
      cover_provider: optionalText(coverProvider),
      cover_release_id: optionalText(coverReleaseId),
      note: optionalText(note),
    });
    if (!ok) return;
    artist = '';
    title = '';
    coverProvider = '';
    coverReleaseId = '';
    note = '';
  }

  function search(item: WishlistItemDto): void {
    const query = wishlistSearchQuery(item.artist, item.title);
    if (query) on_search(query);
  }
</script>

<section class="panel">
  <form class="wishlist-form" onsubmit={submit}>
    <label class="field">
      <span>{t('wishlistArtist')}</span>
      <input type="text" bind:value={artist} required />
    </label>
    <label class="field">
      <span>{t('wishlistTitleLabel')}</span>
      <input type="text" bind:value={title} required />
    </label>
    <label class="field">
      <span>{t('wishlistCoverProvider')}</span>
      <input type="text" bind:value={coverProvider} placeholder={t('wishlistCoverProviderPlaceholder')} />
    </label>
    <label class="field">
      <span>{t('wishlistCoverReleaseId')}</span>
      <input type="text" bind:value={coverReleaseId} />
    </label>
    <label class="field wide">
      <span>{t('wishlistNote')}</span>
      <input type="text" bind:value={note} />
    </label>
    <div class="form-actions">
      <button type="submit" class="primary" disabled={busy} aria-busy={busy}>
        {busy ? t('loading') : t('wishlistAdd')}
      </button>
    </div>
    {#if formErrorText}
      <p class="form-error" role="alert">{formErrorText}</p>
    {/if}
  </form>

  {#if error}
    <div class="banner error" role="alert">
      <span>{error}</span>
      <button type="button" class="ghost tiny" onclick={on_retry}>{t('retry')}</button>
    </div>
  {/if}

  {#if loading && items.length === 0}
    <div class="state" aria-live="polite">
      <span class="pulse" aria-hidden="true"></span>
      <span>{t('wishlistLoading')}</span>
    </div>
  {:else if items.length === 0}
    <div class="state">
      <strong>{t('wishlistEmpty')}</strong>
      <p>{t('wishlistEmptyHint')}</p>
    </div>
  {:else}
    <ul class="wishlist-list">
      {#each items as item (item.id)}
        <li class="wishlist-item">
          <CoverThumb
            provider={item.cover_provider}
            release_id={item.cover_release_id}
            alt={t('newsCoverAlt', { title: item.title })}
          />
          <div class="item-body">
            <div class="item-head">
              <strong>{item.title}</strong>
              <span class="artist">{item.artist}</span>
              {#if item.owned}
                <span class="badge">{t('wishlistOwned')}</span>
              {/if}
            </div>
            {#if item.note}
              <p class="note">{item.note}</p>
            {/if}
            <div class="item-actions">
              <button type="button" class="primary tiny" onclick={() => search(item)}>
                {t('wishlistSearch')}
              </button>
              <button
                type="button"
                class="ghost tiny danger-text"
                disabled={busy}
                onclick={() => void on_delete(item.id)}
              >{t('wishlistDelete')}</button>
            </div>
          </div>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .panel {
    flex: 1;
    min-height: 0;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 0.65rem;
  }
  .wishlist-form {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 0.55rem;
    padding: 0.75rem 0.8rem;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    flex: 1 1 9rem;
    min-width: 0;
  }
  .field.wide {
    flex: 2 1 12rem;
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
  .form-actions {
    flex: none;
  }
  .form-error {
    flex-basis: 100%;
    margin: 0;
    font-size: 0.75rem;
    color: var(--danger);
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
    font-size: 0.8rem;
  }
  .pulse {
    width: 0.55rem;
    height: 0.55rem;
    border-radius: 50%;
    background: var(--accent);
  }
  .wishlist-list {
    flex: 1;
    min-height: 0;
    overflow: auto;
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
  }
  .wishlist-item {
    display: flex;
    gap: 0.7rem;
    padding: 0.65rem;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
  }
  .item-body {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
  }
  .item-head {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0.3rem 0.55rem;
  }
  .item-head strong {
    font-size: 0.88rem;
    overflow-wrap: anywhere;
  }
  .artist {
    font-size: 0.78rem;
    color: var(--accent-2);
    overflow-wrap: anywhere;
  }
  .badge {
    padding: 0.12rem 0.4rem;
    border-radius: 999px;
    border: 1px solid color-mix(in srgb, var(--ok) 50%, var(--line));
    background: color-mix(in srgb, var(--ok) 15%, transparent);
    color: var(--ok);
    font: 600 0.62rem/1.2 var(--font-mono);
    text-transform: uppercase;
  }
  .note {
    margin: 0;
    font-size: 0.76rem;
    color: var(--muted);
    overflow-wrap: anywhere;
  }
  .item-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
  }
  @media (max-width: 640px) {
    .wishlist-item {
      flex-direction: column;
    }
  }
</style>
