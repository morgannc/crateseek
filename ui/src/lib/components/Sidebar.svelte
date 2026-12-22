<script lang="ts">
  import type { SettingsView } from '../ipc';
  import { t, type TranslationKey } from '../i18n.svelte';

  type ViewName = 'search' | 'transfers' | 'browse' | 'library' | 'news' | 'playlists' | 'wishlist' | 'following' | 'settings';

  let {
    view,
    settings,
    on_navigate,
  }: {
    view: ViewName;
    settings: SettingsView;
    on_navigate: (view: ViewName) => void;
  } = $props();

  const navItems: Array<{ id: ViewName; label: TranslationKey }> = [
    { id: 'search', label: 'navSearch' },
    { id: 'transfers', label: 'navTransfers' },
    { id: 'browse', label: 'navBrowse' },
    { id: 'library', label: 'navLibrary' },
    { id: 'news', label: 'navNews' },
    { id: 'playlists', label: 'navPlaylists' },
    { id: 'wishlist', label: 'navWishlist' },
    { id: 'following', label: 'navFollowing' },
    { id: 'settings', label: 'navSettings' },
  ];
</script>

<aside class="sidebar">
  <div class="brand">
    <div class="brand-mark" aria-hidden="true">
      <span></span><span></span><span></span><span></span>
    </div>
    <div>
      <div class="brand-name">CRATESEEK</div>
      <div class="brand-sub">SLSK // {settings.listen_port}</div>
    </div>
  </div>
  <nav aria-label={t('navMain')}>
    {#each navItems as item (item.id)}
      <button
        type="button"
        class={`nav-item${view === item.id ? ' active' : ''}`}
        aria-current={view === item.id ? 'page' : undefined}
        onclick={() => on_navigate(item.id)}
      >
        <span class="nav-tick" aria-hidden="true"></span>
        <span>{t(item.label)}</span>
      </button>
    {/each}
  </nav>
  <div class="sidebar-foot">
    <span class="user-chip" title={settings.username}>{settings.username || t('wizardAccount')}</span>
    <span class="mono-label">v0.1.0</span>
  </div>
</aside>
