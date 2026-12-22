<script lang="ts">
  import type { ScanReportDto, ShareFileDto } from '../ipc';
  import { t } from '../i18n.svelte';
  import { formatBitrate, formatBytes, formatDuration } from '../format';
  import type { TableColumn, TableRow } from '../table';
  import VirtualTable from '../components/VirtualTable.svelte';

  let {
    files,
    loading,
    scanning,
    error,
    report,
    on_rescan,
  }: {
    files: ShareFileDto[];
    loading: boolean;
    scanning: boolean;
    error: string | null;
    report: ScanReportDto | null;
    on_rescan: () => void;
  } = $props();

  let columns = $derived<TableColumn[]>([
    { label: t('colTitle'), sortable: true, width: 'minmax(9rem, 1.2fr)' },
    { label: t('colUser'), sortable: true, width: 'minmax(8rem, 1fr)' },
    { label: t('colFolder'), sortable: true, width: 'minmax(10rem, 1.4fr)' },
    { label: t('colFormat'), sortable: true, width: '5.5rem' },
    { label: t('colBitrate'), sortable: true, align: 'right', width: '7rem' },
    { label: t('colDuration'), sortable: true, align: 'right', width: '6rem' },
    { label: t('colSize'), sortable: true, align: 'right', width: '7rem' },
  ]);

  let rows = $derived<TableRow[]>(
    files.map((file) => ({
      id: file.path,
      cells: [
        file.title ?? file.path.split(/[\\/]/).pop() ?? file.path,
        file.artist ?? '—',
        file.folder,
        file.format ?? '—',
        formatBitrate(file.bitrate),
        formatDuration(file.duration),
        formatBytes(file.size),
      ],
      raw: file,
    })),
  );
</script>

<section class="view">
  <header class="view-head">
    <div>
      <p class="eyebrow">{t('navLibrary')}</p>
      <h1>{t('libraryTitle')}</h1>
    </div>
    <button type="button" class="ghost" disabled={scanning} onclick={on_rescan}>
      {scanning ? t('loading') : t('libraryRescan')}
    </button>
  </header>

  {#if error}
    <div class="banner error" role="alert">{error}</div>
  {/if}
  {#if report}
    <p class="notice">
      {t('libraryScanned', { total: report.total, added: report.added, updated: report.updated, removed: report.removed })}
    </p>
  {/if}

  <div class="table-panel">
    <VirtualTable
      {columns}
      {rows}
      loading={loading || scanning}
      empty_title={t('libraryEmpty')}
      empty_hint={t('libraryEmptyHint')}
    />
  </div>
</section>

<style>
  .notice {
    margin: 0;
    font-size: 0.78rem;
    color: var(--accent-2);
  }
</style>
