<script lang="ts">
  import { onDestroy, onMount, tick } from 'svelte';
  import { t } from '../i18n.svelte';

  let {
    username,
    busy,
    error,
    on_submit,
    on_dismiss,
  }: {
    username: string;
    busy: boolean;
    error: string | null;
    on_submit: (password: string) => Promise<void>;
    on_dismiss: () => void;
  } = $props();

  let password = $state('');
  let localError = $state<string | null>(null);
  let input: HTMLInputElement | undefined = $state();
  let dialog: HTMLDivElement | undefined = $state();
  let restoreFocus: HTMLElement | null = null;

  onMount(() => {
    if (document.activeElement instanceof HTMLElement) restoreFocus = document.activeElement;
    void tick().then(() => input?.focus());
  });

  onDestroy(() => {
    restoreFocus?.focus();
  });

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (!password.trim()) {
      localError = t('passwordRequired');
      return;
    }
    localError = null;
    await on_submit(password);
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
        ? (current <= 0 ? items.length - 1 : current - 1)
        : (current < 0 || current === items.length - 1 ? 0 : current + 1);
      event.preventDefault();
      items[next].focus();
    }
  }
</script>

<svelte:window onkeydown={onkeydown} />

<div class="modal-backdrop">
  <div
    class="password-modal"
    role="dialog"
    aria-modal="true"
    aria-busy={busy}
    aria-labelledby="password-prompt-title"
    aria-describedby="password-prompt-desc"
    bind:this={dialog}
  >
    <header>
      <p class="eyebrow">{t('passwordPromptEyebrow')}</p>
      <h2 id="password-prompt-title">{t('passwordPromptTitle')}</h2>
      <p id="password-prompt-desc">{t('passwordPromptHint', { username })}</p>
    </header>
    <form onsubmit={submit}>
      <label class="field">
        <span>{t('settingsPassword')}</span>
        <input
          bind:this={input}
          type="password"
          bind:value={password}
          autocomplete="current-password"
          disabled={busy}
          required
        />
      </label>
      {#if localError || error}
        <div class="banner error" role="alert">{localError ?? error}</div>
      {/if}
      <div class="actions">
        <button type="button" class="ghost" disabled={busy} onclick={dismiss}>{t('dismiss')}</button>
        <button type="submit" class="primary" disabled={busy}>{busy ? t('loading') : t('unlock')}</button>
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
  .password-modal {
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
