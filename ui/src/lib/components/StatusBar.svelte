<script lang="ts">
  import { locale, setLocale, t, type Locale } from '../i18n.svelte';
  import { theme, toggleTheme } from '../theme.svelte';
  import {
    playerNext,
    playerPrevious,
    playerSeek,
    playerSetVolume,
    playerState,
    playerStop,
    playerToggle,
    translateError,
    type PlayerStateDto,
  } from '../ipc';
  import {
    clampSeek,
    clampVolume,
    formatPlayerTime,
    playerTrackLabel,
  } from '../phase4';

  let { connected, on_connect }: { connected: boolean; on_connect: () => void } = $props();

  const POLL_INTERVAL_MS = 500;

  let player = $state<PlayerStateDto | null>(null);
  let action_error = $state<string | null>(null);
  let poll_failed = $state<string | null>(null);
  let busy = $state(false);
  let dragging_seek = $state(false);
  let drag_position = $state(0);
  let dragging_volume = $state(false);
  let drag_volume = $state(1);
  let destroyed = false;
  let polling = false;

  const current = $derived(player?.current ?? null);
  const duration_ms = $derived(player?.duration_ms ?? null);
  const has_control = $derived(
    player !== null && current !== null && player.queue.length > 0,
  );
  const can_seek = $derived(
    current !== null && duration_ms !== null && duration_ms > 0,
  );
  const track_label = $derived(playerTrackLabel(current));
  const position = $derived(
    dragging_seek ? drag_position : (player?.position_ms ?? 0),
  );
  const volume = $derived(
    dragging_volume ? drag_volume : clampVolume(player?.volume ?? 1),
  );
  const error_message = $derived(
    action_error ??
      poll_failed ??
      (player?.error ? translateError({ code: 'AUDIO', message: player.error }) : null),
  );

  async function refreshPlayer(): Promise<void> {
    if (destroyed || polling) return;
    polling = true;
    try {
      const state = await playerState();
      if (destroyed) return;
      player = state;
      poll_failed = null;
    } catch (error) {
      if (destroyed) return;
      poll_failed = translateError(error);
    } finally {
      polling = false;
    }
  }

  async function runPlayer(action: () => Promise<PlayerStateDto>): Promise<void> {
    if (destroyed || busy) return;
    busy = true;
    try {
      const state = await action();
      if (destroyed) return;
      player = state;
      action_error = null;
      poll_failed = null;
    } catch (error) {
      if (destroyed) return;
      action_error = translateError(error);
    } finally {
      busy = false;
    }
  }

  function handleSeekInput(event: Event): void {
    const value = Number((event.currentTarget as HTMLInputElement).value);
    dragging_seek = true;
    drag_position = clampSeek(value, duration_ms);
  }

  function handleSeekChange(event: Event): void {
    const value = Number((event.currentTarget as HTMLInputElement).value);
    const target = clampSeek(value, duration_ms);
    dragging_seek = false;
    drag_position = target;
    if (!can_seek) return;
    void runPlayer(() => playerSeek(target));
  }

  function handleVolumeInput(event: Event): void {
    const value = Number((event.currentTarget as HTMLInputElement).value);
    dragging_volume = true;
    drag_volume = clampVolume(value);
  }

  function handleVolumeChange(event: Event): void {
    const value = clampVolume(Number((event.currentTarget as HTMLInputElement).value));
    dragging_volume = false;
    drag_volume = value;
    void runPlayer(() => playerSetVolume(value));
  }

  $effect(() => {
    destroyed = false;
    void refreshPlayer();
    const timer = setInterval(() => void refreshPlayer(), POLL_INTERVAL_MS);
    return () => {
      destroyed = true;
      clearInterval(timer);
    };
  });
</script>

<footer class="status-bar">
  <div class="player" role="group" aria-label={track_label || t('playerIdle')} aria-busy={busy}>
    <button
      type="button"
      class="player-btn"
      disabled={!has_control}
      aria-label={t('playerPrevious')}
      onclick={() => void runPlayer(playerPrevious)}
    >
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4 3v10M12 3 5 8l7 5z" /></svg>
    </button>
    <button
      type="button"
      class="player-btn main"
      disabled={!has_control}
      aria-label={player?.playing ? t('playerPause') : t('playerPlay')}
      onclick={() => void runPlayer(playerToggle)}
    >
      {#if player?.playing}
        <svg viewBox="0 0 16 16" aria-hidden="true">
          <rect x="4" y="3" width="3" height="10" />
          <rect x="9" y="3" width="3" height="10" />
        </svg>
      {:else}
        <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4 2.5 13 8 4 13.5z" /></svg>
      {/if}
    </button>
    <button
      type="button"
      class="player-btn"
      disabled={!has_control}
      aria-label={t('playerNext')}
      onclick={() => void runPlayer(playerNext)}
    >
      <svg viewBox="0 0 16 16" aria-hidden="true"><path d="M12 3v10M4 3l7 5-7 5z" /></svg>
    </button>
    <button
      type="button"
      class="player-btn"
      disabled={!current}
      aria-label={t('playerStop')}
      onclick={() => void runPlayer(playerStop)}
    >
      <svg viewBox="0 0 16 16" aria-hidden="true"><rect x="4" y="4" width="8" height="8" /></svg>
    </button>

    <div class="player-info">
      <div class="player-track" aria-live="polite">
        <span class={track_label ? 'player-label active' : 'player-label'}>
          {track_label || t('playerIdle')}
        </span>
        {#if current?.is_preview}
          <span class="player-preview">{t('playerPreview')}</span>
        {/if}
      </div>
      <div class="player-progress">
        <span class="player-time">
          {formatPlayerTime(position)} / {formatPlayerTime(duration_ms)}
        </span>
        <input
          type="range"
          class="player-seek"
          aria-label={t('playerSeek')}
          aria-valuetext={`${formatPlayerTime(position)} / ${formatPlayerTime(duration_ms)}`}
          min="0"
          max={duration_ms ?? 0}
          step="1000"
          value={can_seek ? clampSeek(position, duration_ms) : 0}
          disabled={!can_seek}
          oninput={handleSeekInput}
          onchange={handleSeekChange}
        />
      </div>
      {#if error_message}
        <span class="player-error" role="alert">{t('playerError')}: {error_message}</span>
      {/if}
    </div>

    <input
      type="range"
      class="player-volume"
      aria-label={t('playerVolume')}
      aria-valuetext={`${Math.round(volume * 100)}%`}
      min="0"
      max="1"
      step="0.01"
      value={volume}
      disabled={!player}
      oninput={handleVolumeInput}
      onchange={handleVolumeChange}
    />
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
    <div class={`tuner${connected ? ' live' : ''}`} aria-hidden="true">
      <span></span><span></span><span></span><span></span><span></span><span></span>
    </div>
    <span class={`conn-state${connected ? ' online' : ''}`} role="status" aria-live="polite">
      <span class="conn-dot" aria-hidden="true"></span>
      {connected ? t('connected') : t('disconnected')}
    </span>
    <button type="button" class={connected ? 'ghost' : 'primary'} onclick={on_connect}>
      {connected ? t('disconnect') : t('connect')}
    </button>
  </div>
</footer>
