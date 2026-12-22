<script lang="ts">
  import {
    openExternal,
    playerPlayPreview,
    resolveReleasePreview,
    translateError,
    type ReleaseDto,
  } from '../ipc';
  import { t } from '../i18n.svelte';
  import { isCoverDataUrl, loadCover } from '../covers';
  import { canResolvePreviewSource } from '../phase4';

  let {
    release,
    genre_label,
    on_search,
  }: {
    release: ReleaseDto;
    genre_label: string;
    on_search: (query: string) => void;
  } = $props();

  let cover_state = $state<'loading' | 'ready' | 'missing' | 'error'>('loading');
  let cover_url = $state<string | null>(null);
  let store_error = $state<string | null>(null);
  let opening_store = $state(false);
  let preview_error = $state<string | null>(null);
  let playing_preview = $state(false);
  let resolved_preview_url = $state<string | null>(null);
  const direct_preview_url = $derived(release.preview_url?.trim() || null);
  const preview_url = $derived(direct_preview_url ?? resolved_preview_url);
  const preview_available = $derived(Boolean(preview_url));

  $effect(() => {
    const direct = direct_preview_url;
    const source = release.source;
    const release_id = release.id.trim();
    resolved_preview_url = null;
    if (direct || !canResolvePreviewSource(source) || !release_id) return;
    let cancelled = false;
    void resolveReleasePreview(source, release_id)
      .then((url) => {
        if (cancelled) return;
        resolved_preview_url = url?.trim() || null;
      })
      .catch(() => {
        if (!cancelled) resolved_preview_url = null;
      });
    return () => {
      cancelled = true;
    };
  });

  $effect(() => {
    const cover = release.cover;
    cover_url = null;
    if (!cover) {
      cover_state = 'missing';
      return;
    }
    cover_state = 'loading';
    let cancelled = false;
    void loadCover(cover).then((image) => {
      if (cancelled) return;
      if (image && isCoverDataUrl(image.data_url)) {
        cover_url = image.data_url;
        cover_state = 'ready';
      } else {
        cover_state = 'error';
      }
    });
    return () => {
      cancelled = true;
    };
  });

  function searchOnSoulseek(): void {
    if (!release.search_query.trim()) return;
    on_search(release.search_query);
  }

  async function playPreview(): Promise<void> {
    const url = preview_url;
    if (!url || playing_preview) return;
    playing_preview = true;
    preview_error = null;
    try {
      await playerPlayPreview(release.source, url, release.title, release.artist);
    } catch (error) {
      preview_error = translateError(error);
    } finally {
      playing_preview = false;
    }
  }

  async function openStore(): Promise<void> {
    if (!release.store_url || opening_store) return;
    opening_store = true;
    store_error = null;
    try {
      await openExternal(release.store_url);
    } catch (error) {
      store_error = translateError(error);
    } finally {
      opening_store = false;
    }
  }
</script>

<article class="news-card" aria-label={release.title}>
  <div class="cover">
    {#if cover_state === 'ready' && cover_url}
      <img src={cover_url} alt={t('newsCoverAlt', { title: release.title })} loading="lazy" />
    {:else if cover_state === 'loading'}
      <div class="cover-placeholder loading" role="img" aria-label={t('newsCoverLoading')} aria-busy="true">
        <span class="cover-pulse" aria-hidden="true"></span>
      </div>
    {:else}
      <div class="cover-placeholder" role="img" aria-label={t('newsCoverUnavailable')}>
        <span aria-hidden="true">{t('newsCoverUnavailable')}</span>
      </div>
    {/if}
  </div>

  <div class="card-body">
    <header class="card-head">
      <h2>{release.title}</h2>
      <p class="artist">{release.artist}</p>
    </header>

    <dl class="meta">
      <div>
        <dt>{t('newsLabel')}</dt>
        <dd>{release.label ?? '—'}</dd>
      </div>
      <div>
        <dt>{t('newsDate')}</dt>
        <dd>{release.release_date ?? '—'}</dd>
      </div>
      <div>
        <dt>{t('newsGenre')}</dt>
        <dd>{genre_label}</dd>
      </div>
    </dl>

    <div class="actions">
      <button
        type="button"
        class="primary"
        disabled={!release.search_query.trim()}
        onclick={searchOnSoulseek}
      >
        {t('newsSearchSoulseek')}
      </button>
      {#if preview_available}
        <button
          type="button"
          class="ghost"
          disabled={playing_preview}
          aria-busy={playing_preview}
          onclick={() => void playPreview()}
        >
          {t('newsPreview')}
        </button>
      {/if}
      {#if release.store_url}
        <button
          type="button"
          class="ghost"
          disabled={opening_store}
          aria-busy={opening_store}
          onclick={() => void openStore()}
        >
          {t('newsOpenStore')}
        </button>
      {/if}
    </div>

    {#if preview_error}
      <p class="store-error" role="alert">{t('newsPreviewFailed')} {preview_error}</p>
    {/if}
    {#if store_error}
      <p class="store-error" role="alert">{t('newsOpenStoreFailed')} {store_error}</p>
    {/if}
  </div>
</article>

<style>
  .news-card {
    display: flex;
    flex-direction: column;
    min-width: 0;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
    overflow: hidden;
    transition: border-color 0.15s ease, transform 0.15s ease;
  }
  .news-card:hover {
    border-color: var(--line-strong);
  }
  .cover {
    position: relative;
    aspect-ratio: 1 / 1;
    width: 100%;
    background: var(--surface-2);
    overflow: hidden;
  }
  .cover img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .cover-placeholder {
    width: 100%;
    height: 100%;
    display: grid;
    place-items: center;
    padding: 0.6rem;
    text-align: center;
    color: var(--muted);
    font: 0.7rem/1.3 var(--font-mono);
    letter-spacing: 0.04em;
    background:
      repeating-linear-gradient(
        -45deg,
        transparent 0 10px,
        color-mix(in srgb, var(--line) 45%, transparent) 10px 11px
      ),
      var(--surface-2);
  }
  .cover-placeholder.loading {
    background: var(--surface-2);
  }
  .cover-pulse {
    width: 1.1rem;
    height: 1.1rem;
    border-radius: 50%;
    border: 2px solid var(--line-strong);
    border-top-color: var(--accent);
    animation: spin 0.9s linear infinite;
  }
  .card-body {
    display: flex;
    flex-direction: column;
    gap: 0.65rem;
    padding: 0.8rem;
    flex: 1;
    min-width: 0;
  }
  .card-head { display: flex; flex-direction: column; gap: 0.15rem; min-width: 0; }
  .card-head h2 {
    margin: 0;
    font: 600 0.96rem/1.25 var(--font-display);
    color: var(--text);
    overflow-wrap: anywhere;
  }
  .artist {
    margin: 0;
    font-size: 0.8rem;
    color: var(--accent-2);
    overflow-wrap: anywhere;
  }
  .meta {
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    font-size: 0.74rem;
  }
  .meta > div {
    display: flex;
    justify-content: space-between;
    gap: 0.6rem;
    min-width: 0;
  }
  .meta dt {
    color: var(--muted);
    font: 600 0.6rem/1.4 var(--font-mono);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    flex: none;
  }
  .meta dd {
    margin: 0;
    color: var(--text);
    text-align: right;
    overflow-wrap: anywhere;
  }
  .actions {
    margin-top: auto;
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
  }
  .actions button { flex: 1 1 auto; }
  .store-error {
    margin: 0;
    font-size: 0.72rem;
    color: var(--danger);
    overflow-wrap: anywhere;
  }
  @keyframes spin {
    to { transform: rotate(360deg); }
  }
</style>
