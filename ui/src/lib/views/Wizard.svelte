<script lang="ts">
  import { untrack } from 'svelte';
  import type { SettingsInput, SettingsView } from '../ipc';
  import { t } from '../i18n.svelte';

  let {
    settings,
    busy,
    error,
    on_finish,
  }: {
    settings: SettingsView;
    busy: boolean;
    error: string | null;
    on_finish: (input: SettingsInput) => Promise<void>;
  } = $props();

  let username = $state(untrack(() => settings.username));
  let password = $state('');
  let downloadDir = $state(untrack(() => settings.download_dir));
  let shareFolders = $state(untrack(() => settings.share_folders.join('\n')));
  let listenPort = $state(untrack(() => String(settings.listen_port || 2234)));
  let localError = $state<string | null>(null);

  $effect(() => {
    const next = settings;
    username = next.username;
    downloadDir = next.download_dir;
    shareFolders = next.share_folders.join('\n');
    listenPort = String(next.listen_port || 2234);
  });

  function lines(value: string): string[] {
    return value
      .split('\n')
      .map((line) => line.trim())
      .filter(Boolean);
  }

  async function finish(event: SubmitEvent) {
    event.preventDefault();
    localError = null;
    const folders = lines(shareFolders);
    if (!username.trim() || !password) {
      localError = t('wizardAccountRequired');
      return;
    }
    if (!downloadDir.trim()) {
      localError = t('wizardDownloadRequired');
      return;
    }
    if (folders.length === 0) {
      localError = t('wizardShareRequired');
      return;
    }
    const port = Number(listenPort);
    if (!Number.isInteger(port) || port < 1 || port > 65535) {
      localError = t('listenPortInvalid');
      return;
    }
    await on_finish({
      username: username.trim(),
      listen_port: port,
      download_dir: downloadDir.trim(),
      share_folders: folders,
      upload_slots: 2,
      upload_speed_limit_kbps: null,
      max_search_results: 5000,
      blocked_users: [],
      feed_urls: [],
      first_run_complete: true,
      password,
    });
  }
</script>

<main class="wizard-shell">
  <div class="wizard-card">
    <header>
      <p class="eyebrow">{t('wizardEyebrow')}</p>
      <h1>{t('wizardTitle')}</h1>
      <p class="intro">{t('wizardIntro')}</p>
    </header>

    <form onsubmit={finish}>
      <fieldset>
        <legend>{t('wizardAccount')}</legend>
        <p class="hint">{t('wizardAccountHint')}</p>
        <div class="row">
          <label class="field">
            <span>{t('settingsUsername')}</span>
            <input type="text" bind:value={username} autocomplete="username" required />
          </label>
          <label class="field">
            <span>{t('settingsPassword')}</span>
            <input type="password" bind:value={password} autocomplete="new-password" required />
          </label>
          <label class="field tiny">
            <span>{t('wizardListenPort')}</span>
            <input type="number" min="1" max="65535" bind:value={listenPort} required />
          </label>
        </div>
      </fieldset>

      <fieldset class="share">
        <legend>{t('wizardSharing')}</legend>
        <p class="hint strong">{t('wizardSharingHint')}</p>
        <label class="field">
          <span>{t('settingsShareFolders')}</span>
          <textarea rows="4" bind:value={shareFolders} placeholder={t('wizardSharePlaceholder')}></textarea>
        </label>
        {#if lines(shareFolders).length === 0}
          <p class="requirement" role="status">{t('wizardShareRequired')}</p>
        {/if}
      </fieldset>

      <fieldset>
        <legend>{t('wizardDownload')}</legend>
        <label class="field">
          <span>{t('settingsDownloadDir')}</span>
          <input type="text" bind:value={downloadDir} required />
        </label>
      </fieldset>

      {#if localError}<div class="banner error" role="alert">{localError}</div>{/if}
      {#if error}<div class="banner error" role="alert">{error}</div>{/if}

      <div class="actions">
        <button type="submit" class="primary" disabled={busy || lines(shareFolders).length === 0} aria-busy={busy}>
          {busy ? t('wizardFinishing') : t('wizardFinish')}
        </button>
      </div>
    </form>
  </div>
</main>

<style>
  .wizard-shell {
    min-height: 100vh;
    display: grid;
    place-items: center;
    padding: 2rem 1rem;
    background:
      radial-gradient(circle at 20% 0%, var(--glow) 0%, transparent 55%),
      var(--bg);
  }
  .wizard-card {
    width: min(52rem, 100%);
    border: 1px solid var(--line-strong);
    border-radius: var(--radius-lg);
    background: var(--surface);
    box-shadow: var(--shadow);
    padding: 2rem;
  }
  header h1 {
    margin: 0.2rem 0 0.5rem;
    font: 600 2rem/1.1 var(--font-display);
    letter-spacing: -0.02em;
  }
  .intro { margin: 0 0 1.4rem; color: var(--muted); font-size: 0.92rem; max-width: 40rem; }
  form { display: flex; flex-direction: column; gap: 0.9rem; }
  fieldset {
    border: 1px solid var(--line);
    border-radius: var(--radius);
    padding: 0.9rem 1rem 1rem;
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 0.65rem;
  }
  fieldset.share { border-color: color-mix(in srgb, var(--accent) 60%, var(--line)); }
  legend {
    padding: 0 0.4rem;
    font: 600 0.72rem/1.2 var(--font-body);
    letter-spacing: 0.09em;
    text-transform: uppercase;
    color: var(--accent);
  }
  .row { display: grid; grid-template-columns: 1.2fr 1.2fr 0.6fr; gap: 0.7rem; }
  .field { display: flex; flex-direction: column; gap: 0.3rem; }
  .field span {
    font: 600 0.65rem/1.2 var(--font-body);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--muted);
  }
  .hint { margin: 0; font-size: 0.78rem; color: var(--muted); }
  .hint.strong { color: var(--text); }
  .requirement { margin: 0; font-size: 0.78rem; color: var(--accent); }
  textarea, input { width: 100%; }
  .actions { display: flex; justify-content: flex-end; padding-top: 0.3rem; }
  @media (max-width: 640px) {
    .row { grid-template-columns: 1fr; }
    .wizard-card { padding: 1.25rem; }
  }
</style>
