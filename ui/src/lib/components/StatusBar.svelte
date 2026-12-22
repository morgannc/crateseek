<script lang="ts">
  import { locale, setLocale, t, type Locale } from '../i18n.svelte';
  import { theme, toggleTheme } from '../theme.svelte';

  let { connected, on_connect }: { connected: boolean; on_connect: () => void } = $props();
</script>

<footer class="status-bar">
  <div class="player" aria-label={t('playerIdle')}>
    <button type="button" class="player-btn" disabled aria-label={t('playerPrevious')}>
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4 3v10M12 3 5 8l7 5z"/></svg>
    </button>
    <button type="button" class="player-btn main" disabled aria-label={t('playerPlay')}>
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4 2.5 13 8 4 13.5z"/></svg>
    </button>
    <button type="button" class="player-btn" disabled aria-label={t('playerNext')}>
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M12 3v10M4 3l7 5-7 5z"/></svg>
    </button>
    <span class="player-label">{t('playerIdle')}</span>
  </div>
  <div class="status-right">
    <select
      class="locale-select"
      aria-label={t('language')}
      value={locale()}
      onchange={(event) => setLocale((event.currentTarget as HTMLSelectElement).value as Locale)}
    >
      <option value="en">EN</option>
      <option value="fr">FR</option>
    </select>
    <button type="button" class="ghost tiny" onclick={toggleTheme} aria-label={t('settingsTheme')}>
      {theme() === 'dark' ? t('themeDark') : t('themeLight')}
    </button>
    <div class="tuner" class:live={connected} aria-hidden="true">
      <span></span><span></span><span></span><span></span><span></span><span></span>
    </div>
    <span class="conn-state" class:online={connected}>
      <span class="conn-dot" aria-hidden="true"></span>
      {connected ? t('connected') : t('disconnected')}
    </span>
    <button type="button" class={connected ? 'ghost' : 'primary'} onclick={on_connect}>
      {connected ? t('disconnect') : t('connect')}
    </button>
  </div>
</footer>
