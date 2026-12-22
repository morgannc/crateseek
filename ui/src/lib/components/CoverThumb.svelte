<script lang="ts">
  import { isCoverDataUrl, loadCover } from '../covers';
  import { t } from '../i18n.svelte';
  import { coverRef } from '../phase4';

  let {
    provider,
    release_id,
    alt,
  }: {
    provider: string | null;
    release_id: string | null;
    alt: string;
  } = $props();

  let cover_state = $state<'loading' | 'ready' | 'missing' | 'error'>('loading');
  let url = $state<string | null>(null);

  $effect(() => {
    const ref = coverRef(provider, release_id);
    url = null;
    if (!ref) {
      cover_state = 'missing';
      return;
    }
    cover_state = 'loading';
    let cancelled = false;
    void loadCover(ref).then((image) => {
      if (cancelled) return;
      if (image && isCoverDataUrl(image.data_url)) {
        url = image.data_url;
        cover_state = 'ready';
      } else {
        cover_state = 'error';
      }
    });
    return () => {
      cancelled = true;
    };
  });
</script>

<div class="thumb">
  {#if cover_state === 'ready' && url}
    <img src={url} {alt} loading="lazy" />
  {:else if cover_state === 'loading'}
    <span class="placeholder" role="img" aria-label={t('newsCoverLoading')} aria-busy="true">
      <span class="pulse" aria-hidden="true"></span>
    </span>
  {:else}
    <span class="placeholder" role="img" aria-label={t('newsCoverUnavailable')}>
      {t('newsCoverUnavailable')}
    </span>
  {/if}
</div>

<style>
  .thumb {
    width: 3.5rem;
    height: 3.5rem;
    flex: none;
    border-radius: var(--radius-sm);
    border: 1px solid var(--line);
    background: var(--surface-2);
    overflow: hidden;
  }
  .thumb img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .placeholder {
    width: 100%;
    height: 100%;
    display: grid;
    place-items: center;
    text-align: center;
    padding: 0.2rem;
    color: var(--muted);
    font: 0.5rem/1.15 var(--font-mono);
    background:
      repeating-linear-gradient(
        -45deg,
        transparent 0 6px,
        color-mix(in srgb, var(--line) 45%, transparent) 6px 7px
      ),
      var(--surface-2);
  }
  .pulse {
    width: 0.8rem;
    height: 0.8rem;
    border-radius: 50%;
    border: 2px solid var(--line-strong);
    border-top-color: var(--accent);
    animation: spin 0.9s linear infinite;
  }
  @keyframes spin {
    to { transform: rotate(360deg); }
  }
</style>
