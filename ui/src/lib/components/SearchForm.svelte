<script lang="ts">
  import { untrack } from 'svelte';
  import type { SearchFiltersDto } from '../ipc';
  import { t } from '../i18n.svelte';
  import { parseMinScore } from '../phase5';

  let {
    prefill = '',
    busy,
    error,
    on_start,
  }: {
    prefill?: string;
    busy: boolean;
    error: string | null;
    on_start: (filters: SearchFiltersDto) => Promise<void>;
  } = $props();

  let text = $state(untrack(() => prefill));
  $effect(() => { text = prefill; });
  let excluded = $state('');
  let format = $state('');
  let minBitrate = $state('');
  let minSize = $state('');
  let maxSize = $state('');
  let freeSlot = $state(false);
  let minScore = $state('');
  let formError = $state<string | null>(null);

  function parseOptionalNumber(value: string): number | null {
    const trimmed = value.trim();
    if (!trimmed) return null;
    const parsed = Number(trimmed);
    return Number.isFinite(parsed) && parsed >= 0 ? parsed : null;
  }

  function optionalText(value: string): string | null {
    const trimmed = value.trim();
    return trimmed ? trimmed : null;
  }

  function toMegabytes(value: string): number | null {
    const parsed = parseOptionalNumber(value);
    return parsed === null ? null : Math.round(parsed * 1024 * 1024);
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (!text.trim()) return;
    const parsedScore = parseMinScore(minScore);
    if (!parsedScore.valid) {
      formError = t('searchMinScoreInvalid');
      return;
    }
    formError = null;
    await on_start({
      text: text.trim(),
      excluded_words: excluded
        .split(/[,;\n]/)
        .map((word) => word.trim())
        .filter(Boolean),
      format: optionalText(format),
      min_bitrate: parseOptionalNumber(minBitrate),
      min_size: toMegabytes(minSize),
      max_size: toMegabytes(maxSize),
      free_slot_only: freeSlot,
      min_score: parsedScore.value,
    });
  }
</script>

<form class="search-form" onsubmit={submit}>
  <label class="field grow">
    <span>{t('searchText')}</span>
    <input
      type="search"
      bind:value={text}
      placeholder={t('searchTextPlaceholder')}
      autocomplete="off"
      required
    />
  </label>
  <label class="field">
    <span>{t('searchExcluded')}</span>
    <input type="text" bind:value={excluded} placeholder={t('searchExcludedPlaceholder')} />
  </label>
  <label class="field narrow">
    <span>{t('searchFormat')}</span>
    <input type="text" bind:value={format} placeholder={t('searchFormatPlaceholder')} />
  </label>
  <label class="field tiny">
    <span>{t('searchMinBitrate')}</span>
    <input type="number" min="0" bind:value={minBitrate} />
  </label>
  <label class="field tiny">
    <span>{t('searchMinSize')}</span>
    <input type="number" min="0" bind:value={minSize} />
  </label>
  <label class="field tiny">
    <span>{t('searchMaxSize')}</span>
    <input type="number" min="0" bind:value={maxSize} />
  </label>
  <label class="field tiny">
    <span>{t('searchMinScore')}</span>
    <input type="number" min="0" max="100" step="1" bind:value={minScore} />
  </label>
  <label class="check">
    <input type="checkbox" bind:checked={freeSlot} />
    <span>{t('searchFreeSlot')}</span>
  </label>
  <button class="primary" type="submit" disabled={busy} aria-busy={busy}>{t('searchSubmit')}</button>
</form>

{#if formError || error}
  <div class="banner error" role="alert">{formError ?? error}</div>
{/if}

<style>
  .search-form {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 0.7rem;
    padding: 0.9rem;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
  }
  .field { display: flex; flex-direction: column; gap: 0.3rem; min-width: 7rem; }
  .field.grow { flex: 2 1 18rem; }
  .field.narrow { width: 7rem; }
  .field.tiny { width: 6.2rem; }
  .field span {
    font: 600 0.65rem/1.2 var(--font-body);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--muted);
  }
  .check {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
    font-size: 0.8rem;
    color: var(--text);
    padding-bottom: 0.55rem;
    cursor: pointer;
  }
  .check input { accent-color: var(--accent); width: 0.95rem; height: 0.95rem; }
</style>
