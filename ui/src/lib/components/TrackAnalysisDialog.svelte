<script lang="ts">
  import { onDestroy, onMount, tick, untrack } from 'svelte';
  import { t } from '../i18n.svelte';
  import { formatBpm, parseBpm, parseKey } from '../phase5';
  import type { TrackAnalysisDto } from '../ipc';

  let {
    label,
    analysis,
    busy,
    error,
    on_save,
    on_dismiss,
  }: {
    label: string;
    analysis: TrackAnalysisDto | null;
    busy: boolean;
    error: string | null;
    on_save: (bpm: number | null, key: string | null) => Promise<void>;
    on_dismiss: () => void;
  } = $props();

  function initialBpm(value: TrackAnalysisDto | null): string {
    const bpm = value?.bpm;
    return bpm !== null && bpm !== undefined ? formatBpm(bpm) : '';
  }

  function initialKey(value: TrackAnalysisDto | null): string {
    return value?.key_name ?? value?.key_camelot ?? '';
  }

  let bpmInput = $state(untrack(() => initialBpm(analysis)));
  let keyInput = $state(untrack(() => initialKey(analysis)));
  let localError = $state<string | null>(null);
  let bpmField: HTMLInputElement | undefined = $state();
  let dialog: HTMLDivElement | undefined = $state();
  let restoreFocus: HTMLElement | null = null;

  $effect(() => {
    bpmInput = initialBpm(analysis);
    keyInput = initialKey(analysis);
  });

  onMount(() => {
    if (document.activeElement instanceof HTMLElement) restoreFocus = document.activeElement;
    void tick().then(() => bpmField?.focus());
  });

  onDestroy(() => {
    restoreFocus?.focus();
  });

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    const bpm = parseBpm(bpmInput);
    if (!bpm.valid) {
      localError = t('libraryInvalidBpm');
      return;
    }
    const key = parseKey(keyInput);
    if (!key.valid) {
      localError = t('libraryInvalidKey');
      return;
    }
    localError = null;
    await on_save(bpm.value, key.value);
  }

  function dismiss() {
    if (busy) return;
    on_dismiss();
  }

  function focusable(): HTMLElement[] {
    if (!dialog) return [];
    return Array.from(dialog.querySelectorAll<HTMLElement>('input, button'));
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      dismiss();
      return;
    }
    if (event.key === 'Tab') {
      const items = focusable().filter((item) => !(item as HTMLButtonElement).disabled);
      if (items.length === 0) return;
      const current = items.indexOf(document.activeElement as HTMLElement);
      const next = event.shiftKey
        ? current <= 0
          ? items.length - 1
          : current - 1
        : current < 0 || current === items.length - 1
          ? 0
          : current + 1;
      event.preventDefault();
      items[next].focus();
    }
  }
</script>

<svelte:window onkeydown={onkeydown} />

<div class="modal-backdrop">
  <div
    class="analysis-modal"
    role="dialog"
    aria-modal="true"
    aria-busy={busy}
    aria-labelledby="analysis-dialog-title"
    aria-describedby="analysis-dialog-desc"
    bind:this={dialog}
  >
    <header>
      <p class="eyebrow">{t('libraryEditAnalysis')}</p>
      <h2 id="analysis-dialog-title">{t('libraryEditAnalysis')}</h2>
      <p id="analysis-dialog-desc">{t('libraryEditHint', { file: label })}</p>
    </header>
    <form onsubmit={submit}>
      <label class="field">
        <span>{t('libraryBpmLabel')}</span>
        <input
          bind:this={bpmField}
          type="number"
          min="20"
          max="400"
          step="0.1"
          bind:value={bpmInput}
          placeholder={t('libraryBpmPlaceholder')}
          disabled={busy}
        />
      </label>
      <label class="field">
        <span>{t('libraryKeyLabel')}</span>
        <input
          type="text"
          bind:value={keyInput}
          placeholder={t('libraryKeyPlaceholder')}
          autocomplete="off"
          maxlength="64"
          disabled={busy}
        />
      </label>
      {#if localError || error}
        <div class="banner error" role="alert">{localError ?? error}</div>
      {/if}
      <div class="actions">
        <button type="button" class="ghost" disabled={busy} onclick={dismiss}>
          {t('libraryCancel')}
        </button>
        <button type="submit" class="primary" disabled={busy}>
          {busy ? t('loading') : t('librarySave')}
        </button>
      </div>
    </form>
  </div>
</div>

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    z-index: 200;
    display: grid;
    place-items: center;
    padding: 1.5rem;
    background: rgb(0 0 0 / 55%);
    backdrop-filter: blur(3px);
  }
  .analysis-modal {
    width: min(28rem, 100%);
    display: flex;
    flex-direction: column;
    gap: 1rem;
    padding: 1.25rem;
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-lg);
    background: var(--surface);
    box-shadow: var(--shadow);
  }
  header { display: flex; flex-direction: column; gap: 0.35rem; }
  header .eyebrow { margin: 0; }
  h2 {
    margin: 0;
    font: 600 1.35rem/1.2 var(--font-display);
    letter-spacing: -0.01em;
  }
  header p:last-child { margin: 0; font-size: 0.82rem; color: var(--muted); }
  form { display: flex; flex-direction: column; gap: 0.75rem; }
  .field { display: flex; flex-direction: column; gap: 0.3rem; }
  .field span {
    font: 600 0.65rem/1.2 var(--font-body);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--muted);
  }
  .field input { width: 100%; }
  .actions { display: flex; justify-content: flex-end; gap: 0.5rem; }
</style>
