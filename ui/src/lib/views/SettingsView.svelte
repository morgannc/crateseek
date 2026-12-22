<script lang="ts">
  import { exportLogs, translateError, type SettingsInput, type SettingsView } from '../ipc';
  import { t, locale, setLocale, type Locale, type TranslationKey } from '../i18n.svelte';
  import { theme, toggleTheme } from '../theme.svelte';

  let {
    settings,
    saving,
    error,
    saved,
    on_save,
  }: {
    settings: SettingsView;
    saving: boolean;
    error: string | null;
    saved: boolean;
    on_save: (input: SettingsInput) => Promise<void>;
  } = $props();

  let username = $state('');
  let password = $state('');
  let listenPort = $state('');
  let downloadDir = $state('');
  let shareFolders = $state('');
  let uploadSlots = $state('');
  let speedLimit = $state('');
  let maxResults = $state('');
  let blockedUsers = $state('');
  let feedUrls = $state('');
  let localErrorKey = $state<TranslationKey | null>(null);
  let localError = $derived(localErrorKey ? t(localErrorKey) : null);
  let exportBusy = $state(false);
  let exportError = $state<string | null>(null);
  let exportPath = $state<string | null>(null);

  $effect(() => {
    const next = settings;
    username = next.username;
    listenPort = String(next.listen_port);
    downloadDir = next.download_dir;
    shareFolders = next.share_folders.join('\n');
    uploadSlots = String(next.upload_slots);
    speedLimit = next.upload_speed_limit_kbps === null ? '' : String(next.upload_speed_limit_kbps);
    maxResults = String(next.max_search_results);
    blockedUsers = next.blocked_users.join('\n');
    feedUrls = next.feed_urls.join('\n');
  });

  function lines(value: string): string[] {
    return value
      .split('\n')
      .map((line) => line.trim())
      .filter(Boolean);
  }

  function parseNumber(value: string): number {
    return Number(value.trim());
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    localErrorKey = null;
    const port = parseNumber(listenPort);
    const slots = parseNumber(uploadSlots);
    const max = parseNumber(maxResults);
    const limit = speedLimit.trim() ? parseNumber(speedLimit) : null;
    if (!Number.isInteger(port) || port < 1 || port > 65535) {
      localErrorKey = 'listenPortInvalid';
      return;
    }
    if (!Number.isInteger(slots) || slots < 1) {
      localErrorKey = 'uploadSlotsInvalid';
      return;
    }
    if (!Number.isInteger(max) || max < 1) {
      localErrorKey = 'maxResultsInvalid';
      return;
    }
    if (limit !== null && (!Number.isFinite(limit) || limit < 1)) {
      localErrorKey = 'speedLimitInvalid';
      return;
    }
    await on_save({
      username: username.trim(),
      listen_port: port,
      download_dir: downloadDir.trim(),
      share_folders: lines(shareFolders),
      upload_slots: slots,
      upload_speed_limit_kbps: limit === null ? null : Math.round(limit),
      max_search_results: max,
      blocked_users: lines(blockedUsers),
      feed_urls: lines(feedUrls),
      first_run_complete: true,
      password: password ? password : null,
    });
    password = '';
  }

  async function handleExportLogs(): Promise<void> {
    if (exportBusy) return;
    exportBusy = true;
    exportError = null;
    exportPath = null;
    try {
      exportPath = await exportLogs();
    } catch (error) {
      exportError = translateError(error);
    } finally {
      exportBusy = false;
    }
  }
</script>

<section class="view settings-view">
  <header class="view-head">
    <div>
      <p class="eyebrow">{t('navSettings')}</p>
      <h1>{t('settingsTitle')}</h1>
    </div>
  </header>

  <form class="settings-form" onsubmit={save}>
    <fieldset>
      <legend>{t('settingsAccount')}</legend>
      <div class="grid">
        <label class="field">
          <span>{t('settingsUsername')}</span>
          <input type="text" bind:value={username} autocomplete="username" required />
        </label>
        <label class="field">
          <span>{t('settingsPassword')}</span>
          <input type="password" bind:value={password} autocomplete="current-password" placeholder={t('settingsPasswordKeep')} />
        </label>
      </div>
      <p class={`hint${settings.password_saved ? ' ok' : ''}${!settings.password_saved && settings.password_available ? ' warn' : ''}`}>
        {settings.password_saved
          ? t('settingsPasswordSaved')
          : settings.password_available
            ? t('settingsPasswordSession')
            : t('settingsPasswordMissing')}
      </p>
    </fieldset>

    <fieldset>
      <legend>{t('settingsNetwork')}</legend>
      <div class="grid">
        <label class="field small">
          <span>{t('settingsListenPort')}</span>
          <input type="number" min="1" max="65535" bind:value={listenPort} required />
        </label>
        <label class="field">
          <span>{t('settingsDownloadDir')}</span>
          <input type="text" bind:value={downloadDir} required />
        </label>
      </div>
      <label class="field">
        <span>{t('settingsFeedUrls')}</span>
        <textarea rows="3" bind:value={feedUrls} placeholder={t('settingsFeedPlaceholder')}></textarea>
      </label>
      <p class="hint">{t('settingsFeedHint')}</p>
    </fieldset>

    <fieldset>
      <legend>{t('settingsStorage')}</legend>
      <label class="field">
        <span>{t('settingsShareFolders')}</span>
        <textarea rows="4" bind:value={shareFolders}></textarea>
      </label>
      <p class="hint warn">{t('settingsShareWarning')}</p>
      <div class="grid">
        <label class="field small">
          <span>{t('settingsUploadSlots')}</span>
          <input type="number" min="1" max="50" bind:value={uploadSlots} required />
        </label>
        <label class="field small">
          <span>{t('settingsSpeedLimit')}</span>
          <input type="number" min="0" bind:value={speedLimit} />
        </label>
        <label class="field small">
          <span>{t('settingsMaxResults')}</span>
          <input type="number" min="1" max="100000" bind:value={maxResults} required />
        </label>
      </div>
      <label class="field">
        <span>{t('settingsBlocked')}</span>
        <textarea rows="3" bind:value={blockedUsers}></textarea>
      </label>
    </fieldset>

    <fieldset>
      <legend>{t('settingsAppearance')}</legend>
      <div class="grid">
        <label class="field small">
          <span>{t('settingsLanguage')}</span>
          <select value={locale()} onchange={(event) => setLocale((event.currentTarget as HTMLSelectElement).value as Locale)}>
            <option value="en">English</option>
            <option value="fr">Français</option>
          </select>
        </label>
        <div class="theme-field">
          <span>{t('settingsTheme')}</span>
          <button type="button" class="ghost" onclick={toggleTheme}>
            {theme() === 'dark' ? t('themeDark') : t('themeLight')}
          </button>
        </div>
      </div>
    </fieldset>

    {#if localError}<div class="banner error" role="alert">{localError}</div>{/if}
    {#if error}<div class="banner error" role="alert">{error}</div>{/if}
    {#if saved}<div class="banner ok" role="status">{t('settingsSaved')}</div>{/if}
    {#if exportError}<div class="banner error" role="alert">{exportError}</div>{/if}
    {#if exportPath}<div class="banner ok" role="status">{t('settingsLogsExported', { path: exportPath })}</div>{/if}

    <div class="form-actions">
      <button
        type="button"
        class="ghost"
        disabled={exportBusy || saving}
        aria-busy={exportBusy}
        onclick={() => void handleExportLogs()}
      >
        {exportBusy ? t('settingsExportingLogs') : t('settingsExportLogs')}
      </button>
      <button type="submit" class="primary" disabled={saving || exportBusy} aria-busy={saving}>
        {saving ? t('loading') : t('settingsSave')}
      </button>
    </div>
    <p class="hint">{t('settingsLogsHint')}</p>
  </form>
</section>

<style>
  .settings-view { overflow: auto; }
  .settings-form { display: flex; flex-direction: column; gap: 1rem; max-width: 64rem; padding-bottom: 1.5rem; }
  fieldset {
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
    padding: 1rem 1.1rem 1.1rem;
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
  }
  legend {
    padding: 0 0.4rem;
    font: 600 0.72rem/1.2 var(--font-body);
    letter-spacing: 0.09em;
    text-transform: uppercase;
    color: var(--accent);
  }
  .grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(13rem, 1fr)); gap: 0.8rem; }
  .field { display: flex; flex-direction: column; gap: 0.3rem; }
  .field.small { max-width: 18rem; }
  .field span, .theme-field span {
    font: 600 0.65rem/1.2 var(--font-body);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--muted);
  }
  textarea, input, select { width: 100%; }
  .theme-field { display: flex; flex-direction: column; gap: 0.3rem; align-items: flex-start; }
  .hint { margin: 0; font-size: 0.78rem; color: var(--muted); }
  .hint.ok { color: var(--ok); }
  .hint.warn { color: var(--accent); }
  .form-actions { display: flex; justify-content: flex-end; gap: 0.5rem; flex-wrap: wrap; }
</style>
