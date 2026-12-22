<script lang="ts">
  import { onMount } from 'svelte';
  import {
    analysisStatus,
    cancelAnalysis,
    listSharedAnalysis,
    setTrackAnalysis,
    startAnalysis,
    translateError,
    type AnalysisStatusDto,
    type ScanReportDto,
    type ShareFileDto,
    type SharedTrackAnalysisDto,
  } from '../ipc';
  import { t } from '../i18n.svelte';
  import { formatBitrate, formatBytes, formatDuration } from '../format';
  import {
    formatBpm,
    formatConfidence,
    formatKey,
    formatSource,
  } from '../phase5';
  import type { TableAction, TableColumn, TableRow } from '../table';
  import VirtualTable from '../components/VirtualTable.svelte';
  import TrackAnalysisDialog from '../components/TrackAnalysisDialog.svelte';

  let {
    files,
    loading,
    scanning,
    error,
    report,
    revision = 0,
    on_rescan,
  }: {
    files: ShareFileDto[];
    loading: boolean;
    scanning: boolean;
    error: string | null;
    report: ScanReportDto | null;
    revision?: number;
    on_rescan: () => void | Promise<void>;
  } = $props();

  const BPM_COLUMN = 6;
  const KEY_COLUMN = 7;

  let analysisList = $state<SharedTrackAnalysisDto[]>([]);
  let analysisError = $state<string | null>(null);
  let status = $state<AnalysisStatusDto | null>(null);
  let statusError = $state<string | null>(null);
  let statusBusy = $state(false);
  let selectedId = $state<string | null>(null);
  let editing = $state<ShareFileDto | null>(null);
  let editBusy = $state(false);
  let editError = $state<string | null>(null);
  let mounted = false;
  let lastRevision = -1;

  let columns = $derived<TableColumn[]>([
    { label: t('colTitle'), sortable: true, width: 'minmax(9rem, 1.2fr)' },
    { label: t('colUser'), sortable: true, width: 'minmax(8rem, 1fr)' },
    { label: t('colFolder'), sortable: true, width: 'minmax(10rem, 1.4fr)' },
    { label: t('colFormat'), sortable: true, width: '5.5rem' },
    { label: t('colBitrate'), sortable: true, align: 'right', width: '7rem' },
    { label: t('colDuration'), sortable: true, align: 'right', width: '6rem' },
    { label: t('colBpm'), sortable: true, align: 'right', width: '5rem' },
    { label: t('colKey'), sortable: true, width: '9rem' },
    { label: t('colSize'), sortable: true, align: 'right', width: '7rem' },
  ]);

  let analysisByPath = $derived(
    new Map(analysisList.map((entry) => [entry.path, entry.analysis] as const)),
  );
  let selectedFile = $derived(files.find((file) => file.path === selectedId) ?? null);
  let editingAnalysis = $derived(editing ? (analysisByPath.get(editing.path) ?? null) : null);

  let rows = $derived<TableRow[]>(
    files.map((file) => {
      const analysis = analysisByPath.get(file.path) ?? null;
      const bpmText = formatBpm(analysis?.bpm);
      const keyText = formatKey(analysis?.key_name, analysis?.key_camelot);
      const titles: (string | null | undefined)[] = columns.map(() => undefined);
      if (analysis?.bpm !== null && analysis?.bpm !== undefined) {
        titles[BPM_COLUMN] = t('libraryBpmTooltip', {
          value: bpmText,
          source: formatSource(analysis.bpm_source),
          confidence: formatConfidence(analysis.bpm_confidence),
        });
      }
      if (analysis?.key_name || analysis?.key_camelot) {
        titles[KEY_COLUMN] = t('libraryKeyTooltip', {
          value: keyText,
          source: formatSource(analysis.key_source),
          confidence: formatConfidence(analysis.key_confidence),
        });
      }
      return {
        id: file.path,
        cells: [
          file.title ?? file.path.split(/[\\/]/).pop() ?? file.path,
          file.artist ?? '—',
          file.folder,
          file.format ?? '—',
          formatBitrate(file.bitrate),
          formatDuration(file.duration),
          bpmText,
          keyText,
          formatBytes(file.size),
        ],
        titles,
        raw: file,
      };
    }),
  );

  let actions = $derived<TableAction[]>([
    {
      label: t('libraryEditAnalysis'),
      action: (row) => {
        const file = row.raw as ShareFileDto | undefined;
        if (file) openEdit(file);
      },
    },
  ]);

  async function loadAnalysis(): Promise<void> {
    analysisError = null;
    try {
      analysisList = await listSharedAnalysis();
    } catch (error) {
      analysisError = `${t('libraryAnalysisLoadError')} ${translateError(error)}`;
    }
  }

  async function loadStatus(): Promise<void> {
    statusError = null;
    try {
      status = await analysisStatus();
    } catch (error) {
      statusError = `${t('libraryAnalysisStatusError')} ${translateError(error)}`;
    }
  }

  onMount(() => {
    mounted = true;
    lastRevision = revision;
    void loadAnalysis();
    void loadStatus();
  });

  $effect(() => {
    const current = revision;
    if (!mounted) return;
    if (current === lastRevision) return;
    lastRevision = current;
    void loadAnalysis();
    void loadStatus();
  });

  $effect(() => {
    if (selectedId !== null && !files.some((file) => file.path === selectedId)) {
      selectedId = null;
    }
  });

  async function rescan(): Promise<void> {
    await on_rescan();
    await Promise.all([loadAnalysis(), loadStatus()]);
  }

  async function toggleAnalysis(): Promise<void> {
    if (!status) return;
    const wasCanceled = status.canceled;
    statusBusy = true;
    statusError = null;
    try {
      if (wasCanceled) await startAnalysis();
      else await cancelAnalysis();
      await loadStatus();
    } catch (error) {
      const prefix = wasCanceled
        ? t('libraryAnalysisStartFailed')
        : t('libraryAnalysisCancelFailed');
      statusError = `${prefix} ${translateError(error)}`;
    } finally {
      statusBusy = false;
    }
  }

  function openEdit(file: ShareFileDto): void {
    editError = null;
    editing = file;
  }

  function closeEdit(): void {
    if (editBusy) return;
    editing = null;
    editError = null;
  }

  async function saveAnalysis(bpm: number | null, key: string | null): Promise<void> {
    if (!editing) return;
    editBusy = true;
    editError = null;
    const path = editing.path;
    try {
      const updated = await setTrackAnalysis(path, bpm, key);
      const index = analysisList.findIndex((entry) => entry.path === updated.path);
      if (index >= 0) {
        const next = [...analysisList];
        next[index] = updated;
        analysisList = next;
      } else {
        analysisList = [...analysisList, updated];
      }
      editing = null;
      await loadStatus();
    } catch (error) {
      editError = `${t('libraryAnalysisSaveFailed')} ${translateError(error)}`;
    } finally {
      editBusy = false;
    }
  }

  function fileLabel(file: ShareFileDto): string {
    return file.title ?? file.path.split(/[\\/]/).pop() ?? file.path;
  }
</script>

<section class="view">
  <header class="view-head">
    <div>
      <p class="eyebrow">{t('navLibrary')}</p>
      <h1>{t('libraryTitle')}</h1>
    </div>
    <div class="head-actions">
      <button
        type="button"
        class="ghost"
        disabled={!selectedFile || editBusy}
        aria-busy={editBusy}
        onclick={() => {
          if (selectedFile) openEdit(selectedFile);
        }}
      >
        {t('libraryEditAnalysis')}
      </button>
      <button type="button" class="ghost" disabled={scanning} aria-busy={scanning} onclick={() => void rescan()}>
        {scanning ? t('loading') : t('libraryRescan')}
      </button>
    </div>
  </header>

  <div class="analysis-bar" aria-live="polite">
    <span class="count-pill">{t('libraryAnalysisPending', { count: status?.pending ?? 0 })}</span>
    {#if status?.canceled}
      <span class="muted small">{t('libraryAnalysisCanceled')}</span>
    {/if}
    {#if status}
      <button
        type="button"
        class="ghost tiny"
        disabled={statusBusy}
        aria-busy={statusBusy}
        onclick={() => void toggleAnalysis()}
      >
        {statusBusy
          ? t('loading')
          : status.canceled
            ? t('libraryAnalysisStart')
            : t('libraryAnalysisCancel')}
      </button>
    {:else if !statusError}
      <span class="muted small">{t('loading')}</span>
    {/if}
  </div>

  {#if error}
    <div class="banner error" role="alert">{error}</div>
  {/if}
  {#if analysisError}
    <div class="banner error" role="alert">{analysisError}</div>
  {/if}
  {#if statusError}
    <div class="banner error" role="alert">{statusError}</div>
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
      {actions}
      label={t('libraryTitle')}
      selected_id={selectedId}
      on_select={(row) => (selectedId = row.id)}
      loading={loading || scanning}
      empty_title={t('libraryEmpty')}
      empty_hint={t('libraryEmptyHint')}
    />
  </div>
</section>

{#if editing}
  {#key editing.path}
    <TrackAnalysisDialog
      label={fileLabel(editing)}
      analysis={editingAnalysis}
      busy={editBusy}
      error={editError}
      on_save={saveAnalysis}
      on_dismiss={closeEdit}
    />
  {/key}
{/if}

<style>
  .head-actions { display: flex; flex-wrap: wrap; align-items: center; gap: 0.4rem; }
  .analysis-bar { display: flex; flex-wrap: wrap; align-items: center; gap: 0.5rem; }
  .notice { margin: 0; font-size: 0.78rem; color: var(--accent-2); }
</style>
