<script lang="ts">
  import type { ShareFileDto, TransferDto } from '../ipc';
  import { t } from '../i18n.svelte';
  import { completedDownloadCandidates, sharedFileCandidates } from '../phase4';

  let {
    sharedFiles,
    transfers,
    busy,
    on_add,
  }: {
    sharedFiles: ShareFileDto[];
    transfers: TransferDto[];
    busy: boolean;
    on_add: (path: string, title?: string | null, artist?: string | null) => Promise<boolean>;
  } = $props();

  let pathInput = $state('');
  let quickPath = $state('');

  let sharedCandidates = $derived(sharedFileCandidates(sharedFiles));
  let downloadCandidates = $derived(completedDownloadCandidates(transfers));
  let candidates = $derived([...sharedCandidates, ...downloadCandidates]);
  let candidateMap = $derived(new Map(candidates.map((candidate) => [candidate.path, candidate])));

  async function submit(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    const path = pathInput.trim();
    if (!path) return;
    if (await on_add(path)) pathInput = '';
  }

  async function addQuick(): Promise<void> {
    const candidate = candidateMap.get(quickPath);
    if (!candidate) return;
    if (await on_add(candidate.path, candidate.title, candidate.artist)) quickPath = '';
  }
</script>

<div class="add-block">
  <h3>{t('playlistAddLocal')}</h3>
  <form class="add-form" onsubmit={submit}>
    <label class="field grow">
      <span>{t('playlistPath')}</span>
      <input
        type="text"
        bind:value={pathInput}
        placeholder={t('playlistPathPlaceholder')}
        autocomplete="off"
      />
    </label>
    <button type="submit" class="ghost" disabled={busy || !pathInput.trim()}>
      {t('playlistAddFile')}
    </button>
  </form>

  {#if candidates.length > 0}
    <div class="add-form">
      <label class="field grow">
        <span>{t('playlistQuickAdd')}</span>
        <select bind:value={quickPath}>
          <option value="">{t('playlistQuickAddPlaceholder')}</option>
          {#if sharedCandidates.length > 0}
            <optgroup label={t('playlistQuickAddShared')}>
              {#each sharedCandidates as candidate (candidate.path)}
                <option value={candidate.path}>{candidate.label}</option>
              {/each}
            </optgroup>
          {/if}
          {#if downloadCandidates.length > 0}
            <optgroup label={t('playlistQuickAddTransfers')}>
              {#each downloadCandidates as candidate (candidate.path)}
                <option value={candidate.path}>{candidate.label}</option>
              {/each}
            </optgroup>
          {/if}
        </select>
      </label>
      <button type="button" class="ghost" disabled={busy || !quickPath} onclick={() => void addQuick()}>
        {t('playlistAddQuick')}
      </button>
    </div>
  {:else}
    <p class="hint">{t('playlistQuickAddEmpty')}</p>
  {/if}
</div>

<style>
  .add-block {
    display: flex;
    flex-direction: column;
    gap: 0.45rem;
    padding: 0.65rem 0.8rem;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
  }
  h3 {
    margin: 0;
    font: 600 0.68rem/1.2 var(--font-mono);
    letter-spacing: 0.09em;
    text-transform: uppercase;
    color: var(--muted);
  }
  .add-form {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 0.45rem;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
  }
  .field.grow {
    flex: 1 1 14rem;
    min-width: 0;
  }
  .field span {
    font: 600 0.62rem/1.2 var(--font-body);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--muted);
  }
  input,
  select {
    width: 100%;
    min-width: 0;
  }
  .hint {
    margin: 0;
    font-size: 0.74rem;
    color: var(--muted);
  }
</style>
