<script lang="ts">
  import type { ShareFileDto, SettingsView, TransferDto } from '../ipc';
  import { t } from '../i18n.svelte';
  import PlaylistPanel from '../components/PlaylistPanel.svelte';

  let {
    settings,
    sharedFiles,
    transfers,
  }: {
    settings: SettingsView;
    sharedFiles: ShareFileDto[];
    transfers: TransferDto[];
  } = $props();
</script>

<section class="view">
  <header class="view-head">
    <div>
      <p class="eyebrow">{t('navPlaylists')}</p>
      <h1>{t('playlistsTitle')}</h1>
    </div>
  </header>
  <PlaylistPanel {settings} {sharedFiles} {transfers} />
</section>
