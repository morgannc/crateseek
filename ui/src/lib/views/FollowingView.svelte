<script lang="ts">
  import { onMount } from 'svelte';
  import {
    addFollow,
    checkFollows,
    followProviders,
    listFollows,
    markAllFollowsSeen,
    removeFollow,
    translateError,
    type FollowDto,
    type FollowProviderDto,
  } from '../ipc';
  import { t } from '../i18n.svelte';
  import { providersForKind, providerLabelKey, type FollowKind } from '../phase4';
  import FollowCard from '../components/FollowCard.svelte';

  let { revision = 0 }: { revision?: number } = $props();

  let follows = $state<FollowDto[]>([]);
  let providers = $state<FollowProviderDto[]>([]);
  let loading = $state(true);
  let loadError = $state<string | null>(null);
  let actionError = $state<string | null>(null);
  let notice = $state<string | null>(null);
  let busy = $state(false);
  let expandedId = $state<number | null>(null);
  let cardsReload = $state(0);
  let kind = $state<FollowKind>('artist');
  let provider = $state('');
  let providerId = $state('');
  let name = $state('');
  let mounted = false;
  let lastRevision = -1;

  let availableProviders = $derived(providersForKind(providers, kind));

  $effect(() => {
    const choices = availableProviders;
    if (choices.some((item) => item.provider === provider)) return;
    const fallback =
      kind === 'label'
        ? choices.find((item) => item.provider === 'musicbrainz') ?? choices[0]
        : choices.find((item) => item.provider === 'musicbrainz') ?? choices[0];
    provider = fallback?.provider ?? '';
  });

  onMount(() => {
    mounted = true;
    lastRevision = revision;
    void loadAll(true);
  });

  $effect(() => {
    const current = revision;
    if (!mounted) return;
    if (current === lastRevision) return;
    lastRevision = current;
    cardsReload += 1;
    void loadAll(false);
  });

  async function loadAll(showLoading: boolean): Promise<void> {
    if (showLoading) loading = true;
    loadError = null;
    try {
      follows = await listFollows();
      if (expandedId !== null && !follows.some((item) => item.id === expandedId)) expandedId = null;
    } catch (error) {
      loadError = `${t('followingLoadError')} ${translateError(error)}`;
    } finally {
      loading = false;
    }
    try {
      providers = await followProviders();
    } catch (error) {
      actionError = `${t('followingProvidersError')} ${translateError(error)}`;
    }
  }

  async function submitFollow(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    actionError = null;
    notice = null;
    const cleanProvider = provider.trim();
    const cleanId = providerId.trim();
    if (!cleanProvider || !cleanId) {
      actionError = t('followingRequired');
      return;
    }
    busy = true;
    try {
      const created = await addFollow(kind, cleanProvider, cleanId, name.trim());
      follows = [created, ...follows];
      providerId = '';
      name = '';
    } catch (error) {
      actionError = `${t('followingAddFailed')} ${translateError(error)}`;
    } finally {
      busy = false;
    }
  }

  async function removeItem(id: number): Promise<void> {
    actionError = null;
    notice = null;
    busy = true;
    try {
      const removed = await removeFollow(id);
      if (!removed) {
        actionError = t('followingRemoveFailed');
        return;
      }
      follows = follows.filter((item) => item.id !== id);
      if (expandedId === id) expandedId = null;
    } catch (error) {
      actionError = `${t('followingRemoveFailed')} ${translateError(error)}`;
    } finally {
      busy = false;
    }
  }

  async function markAllSeen(): Promise<void> {
    actionError = null;
    notice = null;
    busy = true;
    try {
      await markAllFollowsSeen();
      cardsReload += 1;
    } catch (error) {
      actionError = `${t('followingMarkSeenFailed')} ${translateError(error)}`;
    } finally {
      busy = false;
    }
  }

  async function checkNow(): Promise<void> {
    actionError = null;
    notice = null;
    busy = true;
    try {
      const events = await checkFollows();
      await loadAll(false);
      cardsReload += 1;
      notice = t('followingChecked', { count: events.length });
    } catch (error) {
      actionError = `${t('followingCheckFailed')} ${translateError(error)}`;
    } finally {
      busy = false;
    }
  }

  function providerLabel(value: string): string {
    const key = providerLabelKey(value);
    return key ? t(key) : value;
  }
</script>

<section class="view">
  <header class="view-head">
    <div>
      <p class="eyebrow">{t('navFollowing')}</p>
      <h1>{t('followingTitle')}</h1>
    </div>
    <div class="head-actions">
      {#if follows.length > 0}
        <span class="count-pill">{follows.length}</span>
      {/if}
      <button type="button" class="ghost" disabled={busy} onclick={() => void markAllSeen()}>
        {t('followingMarkAllSeen')}
      </button>
      <button type="button" class="primary" disabled={busy} onclick={() => void checkNow()}>
        {busy ? t('loading') : t('followingCheckNow')}
      </button>
    </div>
  </header>

  {#if actionError}
    <div class="banner error" role="alert">{actionError}</div>
  {/if}
  {#if notice}
    <div class="banner ok" role="status">{notice}</div>
  {/if}

  <details class="help" open>
    <summary>{t('followingHelpTitle')}</summary>
    <ul>
      <li>{t('followingHelpProviders')}</li>
      <li>{t('followingHelpFirstCheck')}</li>
      <li>{t('followingHelpSchedule')}</li>
      <li>{t('followingHelpManual')}</li>
    </ul>
  </details>

  {#if loading && follows.length === 0}
    <div class="state" aria-live="polite">
      <span class="pulse" aria-hidden="true"></span>
      <span>{t('followingLoading')}</span>
    </div>
  {:else if loadError && follows.length === 0}
    <div class="state" role="alert">
      <strong>{t('followingLoadError')}</strong>
      <p>{loadError}</p>
      <button type="button" class="ghost" onclick={() => void loadAll(true)}>{t('retry')}</button>
    </div>
  {:else}
    <form class="follow-form" onsubmit={submitFollow}>
      <label class="field kind-field">
        <span>{t('followingKind')}</span>
        <select bind:value={kind}>
          <option value="artist">{t('followingKindArtist')}</option>
          <option value="label">{t('followingKindLabel')}</option>
        </select>
      </label>
      <label class="field provider-field">
        <span>{t('followingProvider')}</span>
        <select bind:value={provider} disabled={availableProviders.length === 0}>
          {#if availableProviders.length === 0}
            <option value="">{t('followingNoProviders')}</option>
          {:else}
            {#each availableProviders as item (item.provider)}
              <option value={item.provider}>{providerLabel(item.provider)}</option>
            {/each}
          {/if}
        </select>
      </label>
      <label class="field id-field">
        <span>{t('followingProviderId')}</span>
        <input
          type="text"
          bind:value={providerId}
          placeholder={t('followingProviderIdPlaceholder')}
          autocomplete="off"
        />
      </label>
      <label class="field name-field">
        <span>{t('followingName')}</span>
        <input type="text" bind:value={name} autocomplete="off" />
      </label>
      <div class="form-actions">
        <button type="submit" class="primary" disabled={busy || availableProviders.length === 0}>
          {t('followingAdd')}
        </button>
      </div>
      {#if kind === 'label'}
        <p class="hint">{t('followingLabelHint')}</p>
      {/if}
      {#if availableProviders.length === 0 && providers.length > 0}
        <p class="hint warn">{t('followingNoProviders')}</p>
      {/if}
    </form>

    {#if loadError}
      <div class="banner error" role="alert">{loadError}</div>
    {/if}

    {#if follows.length === 0}
      <div class="state">
        <strong>{t('followingEmpty')}</strong>
        <p>{t('followingEmptyHint')}</p>
      </div>
    {:else}
      <div class="follow-list">
        {#each follows as follow (follow.id)}
          <FollowCard
            {follow}
            expanded={expandedId === follow.id}
            {busy}
            reload_token={cardsReload}
            on_toggle={() => (expandedId = expandedId === follow.id ? null : follow.id)}
            on_remove={removeItem}
          />
        {/each}
      </div>
    {/if}
  {/if}
</section>

<style>
  .head-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem;
  }
  .help {
    padding: 0.6rem 0.8rem;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
    font-size: 0.78rem;
    color: var(--muted);
  }
  .help summary {
    cursor: pointer;
    color: var(--text);
    font-weight: 600;
  }
  .help ul {
    margin: 0.45rem 0 0;
    padding-left: 1.1rem;
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
  }
  .follow-form {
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
    min-width: 0;
  }
  .kind-field {
    flex: 0 1 8rem;
  }
  .provider-field {
    flex: 0 1 10rem;
  }
  .id-field {
    flex: 1 1 12rem;
  }
  .name-field {
    flex: 1 1 12rem;
  }
  .field span {
    font: 600 0.62rem/1.2 var(--font-body);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--muted);
  }
  .field input,
  .field select {
    width: 100%;
  }
  .form-actions {
    flex: none;
  }
  .hint {
    flex-basis: 100%;
    margin: 0;
    font-size: 0.74rem;
    color: var(--muted);
  }
  .hint.warn {
    color: var(--accent);
  }
  .follow-list {
    flex: 1;
    min-height: 0;
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: 0.55rem;
    padding-right: 0.15rem;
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
</style>
