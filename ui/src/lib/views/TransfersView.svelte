<script lang="ts">
  import { SvelteMap } from 'svelte/reactivity';
  import { translateError, type TransferDto } from '../ipc';
  import { t } from '../i18n.svelte';
  import { formatBytes, formatSpeed, progressPercent } from '../format';
  import { TransferSpeedTracker } from '../transfer-speed';
  import type { TableAction, TableColumn, TableRow } from '../table';
  import VirtualTable from '../components/VirtualTable.svelte';

  let {
    transfers,
    error,
    loading,
    on_pause,
    on_resume,
    on_retry,
    on_cancel,
    on_open_file,
    on_reveal_file,
    on_play,
  }: {
    transfers: TransferDto[];
    error: string | null;
    loading: boolean;
    on_pause: (id: number) => void;
    on_resume: (id: number) => void;
    on_retry: (id: number) => void;
    on_cancel: (id: number) => void;
    on_open_file: (id: number) => void;
    on_reveal_file: (id: number) => void;
    on_play: (id: number) => void;
  } = $props();

  let selectedId = $state<number | null>(null);
  let selected = $derived(transfers.find((item) => item.id === selectedId) ?? null);
  const speedTracker = new TransferSpeedTracker();
  const speeds = new SvelteMap<number, number>();

  $effect(() => {
    const current = transfers;
    const next = speedTracker.update(current, performance.now());
    speeds.clear();
    for (const [id, speed] of next) speeds.set(id, speed);
  });

  function isCompletedDownload(transfer: TransferDto): boolean {
    return transfer.direction === 'download' && transfer.state === 'completed';
  }

  function stateLabel(transfer: TransferDto): string {
    switch (transfer.state) {
      case 'queued': return t('stateQueued');
      case 'connecting': return t('stateConnecting');
      case 'transferring': return t('stateTransferring');
      case 'paused': return t('statePaused');
      case 'completed': return t('stateCompleted');
      case 'failed': return t('stateFailed');
      default: return transfer.state;
    }
  }

  function fileName(path: string): string {
    const parts = path.split(/[\\/]/);
    return parts[parts.length - 1] || path;
  }

  let columns = $derived<TableColumn[]>([
    { label: t('colDirection'), sortable: true, width: '6.5rem' },
    { label: t('colUser'), sortable: true, width: '9rem' },
    { label: t('colFile'), sortable: true, width: 'minmax(14rem, 2fr)' },
    { label: t('colSize'), sortable: true, align: 'right', width: '7rem' },
    { label: t('colProgress'), sortable: true, align: 'right', width: '12rem' },
    { label: t('colSpeed'), sortable: true, align: 'right', width: '7.5rem' },
    { label: t('colState'), sortable: true, width: '10rem' },
  ]);

  let rows = $derived<TableRow[]>(
    transfers.map((item) => {
      const pct = progressPercent(item.offset, item.size);
      const speed = item.state === 'transferring' ? formatSpeed(speeds.get(item.id)) : '—';
      const label =
        stateLabel(item) +
        (item.error ? ` — ${translateError({ code: 'TRANSFER', message: item.error })}` : '');
      return {
        id: String(item.id),
        cells: [
          item.direction === 'download' ? t('download') : t('upload'),
          item.username,
          fileName(item.remote_path),
          formatBytes(item.size),
          `${formatBytes(item.offset)} · ${pct}%`,
          speed,
          label,
        ],
        raw: item,
      };
    }),
  );

  let actions = $derived<TableAction[]>([
    {
      label: t('pause'),
      action: (row) => on_pause((row.raw as TransferDto).id),
      disabled: (row) => !['queued', 'connecting', 'transferring'].includes((row.raw as TransferDto).state),
    },
    {
      label: t('resume'),
      action: (row) => on_resume((row.raw as TransferDto).id),
      disabled: (row) => (row.raw as TransferDto).state !== 'paused',
    },
    {
      label: t('retryTransfer'),
      action: (row) => on_retry((row.raw as TransferDto).id),
      disabled: (row) => !['paused', 'failed'].includes((row.raw as TransferDto).state),
    },
    {
      label: t('cancelTransfer'),
      action: (row) => on_cancel((row.raw as TransferDto).id),
    },
    {
      label: t('playerPlay'),
      action: (row) => on_play((row.raw as TransferDto).id),
      hidden: (row) => !isCompletedDownload(row.raw as TransferDto),
    },
    {
      label: t('transferOpenFile'),
      action: (row) => on_open_file((row.raw as TransferDto).id),
      hidden: (row) => !isCompletedDownload(row.raw as TransferDto),
    },
    {
      label: t('transferRevealFile'),
      action: (row) => on_reveal_file((row.raw as TransferDto).id),
      hidden: (row) => !isCompletedDownload(row.raw as TransferDto),
    },
  ]);
</script>

<section class="view">
  <header class="view-head">
    <div>
      <p class="eyebrow">{t('navTransfers')}</p>
      <h1>{t('transfersTitle')}</h1>
    </div>
  </header>

  {#if error && transfers.length > 0}
    <div class="banner error" role="alert">{error}</div>
  {/if}

  <div class="table-panel">
    <VirtualTable
      {columns}
      {rows}
      {actions}
      label={t('transfersTitle')}
      loading={loading}
      error={transfers.length === 0 ? error : null}
      selected_id={selectedId === null ? null : String(selectedId)}
      empty_title={t('transfersEmpty')}
      empty_hint={t('transfersEmptyHint')}
      on_select={(row) => (selectedId = Number(row.id))}
    />
  </div>

  <div class="action-bar" aria-live="polite">
    {#if selected}
      <span class="selected-label">{t('transfersSelected')}: {fileName(selected.remote_path)}</span>
      <div class="action-buttons">
        <button type="button" class="ghost" disabled={!['queued', 'connecting', 'transferring'].includes(selected.state)} onclick={() => on_pause(selected.id)}>{t('pause')}</button>
        <button type="button" class="ghost" disabled={selected.state !== 'paused'} onclick={() => on_resume(selected.id)}>{t('resume')}</button>
        <button type="button" class="ghost" disabled={!['paused', 'failed'].includes(selected.state)} onclick={() => on_retry(selected.id)}>{t('retryTransfer')}</button>
        <button type="button" class="ghost danger-text" onclick={() => on_cancel(selected.id)}>{t('cancelTransfer')}</button>
        {#if isCompletedDownload(selected)}
          <button type="button" class="ghost" onclick={() => on_play(selected.id)}>{t('playerPlay')}</button>
          <button type="button" class="ghost" onclick={() => on_open_file(selected.id)}>{t('transferOpenFile')}</button>
          <button type="button" class="ghost" onclick={() => on_reveal_file(selected.id)}>{t('transferRevealFile')}</button>
        {/if}
      </div>
    {:else}
      <span class="selected-label muted">{t('transfersNoSelection')}</span>
    {/if}
  </div>

  {#if transfers.length === 0 && !loading && !error}
    <p class="sr-only">{t('transfersEmptyHint')}</p>
  {/if}
</section>

<style>
  .action-bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 0.6rem;
    padding: 0.65rem 0.8rem;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
    min-height: 3rem;
  }
  .selected-label {
    font-size: 0.8rem;
    color: var(--text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .action-buttons {
    display: flex;
    gap: 0.35rem;
    flex-wrap: wrap;
  }
  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
  }
</style>
