<script lang="ts">
  import {
    listFollowReleases,
    markFollowSeen,
    openExternal,
    translateError,
    type FollowDto,
    type FollowReleaseDto,
  } from '../ipc';
  import { t } from '../i18n.svelte';
  import { formatTimestamp, providerLabelKey } from '../phase4';
  import CoverThumb from './CoverThumb.svelte';

  let {
    follow,
    expanded,
    busy,
    reload_token,
    on_toggle,
    on_remove,
  }: {
    follow: FollowDto;
    expanded: boolean;
    busy: boolean;
    reload_token: number;
    on_toggle: () => void;
    on_remove: (id: number) => Promise<void>;
  } = $props();

  let releases = $state<FollowReleaseDto[]>([]);
  let loading = $state(false);
  let loadError = $state<string | null>(null);
  let localBusy = $state(false);
  let storeBusy = $state(false);
  let storeError = $state<string | null>(null);
  let lastToken = -1;
  let wasExpanded = false;

  $effect(() => {
    const isExpanded = expanded;
    const token = reload_token;
    if (!isExpanded) {
      wasExpanded = false;
      return;
    }
    if (wasExpanded && token === lastToken) return;
    wasExpanded = true;
    lastToken = token;
    void loadReleases();
  });

  async function loadReleases(): Promise<void> {
    loading = true;
    loadError = null;
    try {
      releases = await listFollowReleases(follow.id);
    } catch (error) {
      loadError = `${t('followingReleasesLoadError')} ${translateError(error)}`;
    } finally {
      loading = false;
    }
  }

  async function markSeen(): Promise<void> {
    localBusy = true;
    loadError = null;
    storeError = null;
    try {
      await markFollowSeen(follow.id);
      releases = releases.map((release) => ({ ...release, is_new: false }));
      await loadReleases();
    } catch (error) {
      loadError = `${t('followingMarkSeenFailed')} ${translateError(error)}`;
    } finally {
      localBusy = false;
    }
  }

  async function openStore(url: string | null): Promise<void> {
    if (!url || storeBusy) return;
    storeBusy = true;
    storeError = null;
    try {
      await openExternal(url);
    } catch (error) {
      storeError = `${t('newsOpenStoreFailed')} ${translateError(error)}`;
    } finally {
      storeBusy = false;
    }
  }

  function providerLabel(value: string): string {
    const key = providerLabelKey(value);
    return key ? t(key) : value;
  }
</script>

<article class="follow-card">
  <div class="follow-row">
    <button type="button" class="follow-toggle" aria-expanded={expanded} onclick={on_toggle}>
      <span class="chevron" aria-hidden="true">{expanded ? '▾' : '▸'}</span>
      <span class="follow-title">{follow.name || follow.provider_id}</span>
    </button>
    {#if follow.has_new}
      <span class="badge">{t('followingNew')}</span>
    {/if}
    <div class="follow-meta">
      <span class="tag">{follow.kind === 'label' ? t('followingKindLabel') : t('followingKindArtist')}</span>
      <span class="tag provider">{providerLabel(follow.provider)}</span>
      <span class="checked">
        {follow.last_checked_at
          ? t('followingLastChecked', { time: formatTimestamp(follow.last_checked_at) })
          : t('followingNeverChecked')}
      </span>
    </div>
    <button
      type="button"
      class="ghost tiny"
      disabled={busy || localBusy}
      aria-busy={localBusy}
      onclick={() => void markSeen()}
    >{t('followingMarkSeen')}</button>
    <button
      type="button"
      class="ghost tiny danger-text remove"
      disabled={busy || localBusy}
      onclick={() => void on_remove(follow.id)}
    >{t('followingRemove')}</button>
  </div>

  {#if expanded}
    <div class="releases">
      <div class="releases-head">
        <h3>{t('followingReleases')}</h3>
      </div>
      {#if loadError}
        <div class="banner error" role="alert">{loadError}</div>
      {/if}
      {#if storeError}
        <div class="banner error" role="alert">{storeError}</div>
      {/if}
      {#if loading && releases.length === 0}
        <p class="muted small" aria-live="polite">{t('followingReleasesLoading')}</p>
      {:else if releases.length === 0}
        <div class="release-empty">
          <strong>{t('followingReleasesEmpty')}</strong>
          <p>{t('followingReleasesEmptyHint')}</p>
        </div>
      {:else}
        <ul class="release-list">
          {#each releases as release (release.id)}
            <li class="release">
              <CoverThumb
                provider={release.cover_provider}
                release_id={release.cover_release_id}
                alt={t('newsCoverAlt', { title: release.title })}
              />
              <div class="release-body">
                <div class="release-head">
                  <strong>{release.title}</strong>
                  {#if release.is_new}
                    <span class="badge">{t('followingNew')}</span>
                  {/if}
                </div>
                <p class="release-artist">{release.artist}</p>
                <dl class="meta">
                  <div>
                    <dt>{t('newsLabel')}</dt>
                    <dd>{release.label ?? '—'}</dd>
                  </div>
                  <div>
                    <dt>{t('newsDate')}</dt>
                    <dd>{release.release_date ?? '—'}</dd>
                  </div>
                </dl>
                {#if release.store_url}
                  <button
                    type="button"
                    class="ghost tiny"
                    disabled={storeBusy}
                    onclick={() => void openStore(release.store_url)}
                  >{t('newsOpenStore')}</button>
                {/if}
              </div>
            </li>
          {/each}
        </ul>
      {/if}
    </div>
  {/if}
</article>

<style>
  .follow-card {
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
    overflow: hidden;
  }
  .follow-row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem 0.7rem;
    padding: 0.55rem 0.7rem;
  }
  .follow-toggle {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    min-width: 0;
    border: 0;
    background: transparent;
    color: var(--text);
    padding: 0.15rem 0;
    text-align: left;
    font: 600 0.88rem/1.25 var(--font-display);
  }
  .follow-toggle:hover {
    color: var(--accent);
  }
  .chevron {
    color: var(--accent-2);
    font-size: 0.75rem;
  }
  .follow-title {
    overflow-wrap: anywhere;
  }
  .follow-meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.35rem;
    flex: 1;
    min-width: 0;
  }
  .tag {
    padding: 0.12rem 0.4rem;
    border-radius: 999px;
    border: 1px solid var(--line);
    color: var(--muted);
    font: 600 0.6rem/1.2 var(--font-mono);
    letter-spacing: 0.04em;
  }
  .tag.provider {
    color: var(--accent-2);
    border-color: color-mix(in srgb, var(--accent-2) 40%, var(--line));
  }
  .checked {
    font-size: 0.7rem;
    color: var(--muted);
  }
  .remove {
    flex: none;
  }
  .releases {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    padding: 0.65rem 0.7rem 0.75rem;
    border-top: 1px solid var(--line);
    background: color-mix(in srgb, var(--surface-2) 55%, var(--surface));
  }
  .releases-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.6rem;
  }
  .releases-head h3 {
    margin: 0;
    font: 600 0.65rem/1.2 var(--font-mono);
    letter-spacing: 0.09em;
    text-transform: uppercase;
    color: var(--muted);
  }
  .release-empty {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
    padding: 0.6rem;
    border: 1px dashed var(--line);
    border-radius: var(--radius-sm);
    color: var(--muted);
    text-align: center;
  }
  .release-empty strong {
    color: var(--text);
    font-size: 0.82rem;
  }
  .release-empty p {
    margin: 0;
    font-size: 0.74rem;
  }
  .release-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
  }
  .release {
    display: flex;
    gap: 0.6rem;
    padding: 0.55rem;
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
    background: var(--surface);
  }
  .release-body {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
  }
  .release-head {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0.35rem;
  }
  .release-head strong {
    font-size: 0.84rem;
    overflow-wrap: anywhere;
  }
  .badge {
    padding: 0.1rem 0.38rem;
    border-radius: 999px;
    border: 1px solid color-mix(in srgb, var(--accent) 60%, var(--line));
    background: color-mix(in srgb, var(--accent) 18%, transparent);
    color: var(--accent);
    font: 700 0.58rem/1.2 var(--font-mono);
    text-transform: uppercase;
  }
  .release-artist {
    margin: 0;
    font-size: 0.76rem;
    color: var(--accent-2);
    overflow-wrap: anywhere;
  }
  .meta {
    margin: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 0.2rem 0.75rem;
    font-size: 0.72rem;
  }
  .meta > div {
    display: flex;
    gap: 0.3rem;
    align-items: baseline;
  }
  .meta dt {
    color: var(--muted);
    font: 600 0.58rem/1.4 var(--font-mono);
    letter-spacing: 0.07em;
    text-transform: uppercase;
  }
  .meta dd {
    margin: 0;
    overflow-wrap: anywhere;
  }
  .release-body button {
    align-self: flex-start;
  }
</style>
