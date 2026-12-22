<script lang="ts">
  import type { BrowseSharesDto, FileDto, FolderDto } from '../ipc';
  import { t } from '../i18n.svelte';
  import { formatBitrate, formatBytes, formatDuration } from '../format';

  let {
    browse,
    loading,
    error,
    on_browse,
    on_load_folder,
    on_download_file,
    on_download_folder,
  }: {
    browse: BrowseSharesDto | null;
    loading: boolean;
    error: string | null;
    on_browse: (username: string) => Promise<void>;
    on_load_folder: (username: string, folder: string) => Promise<void>;
    on_download_file: (username: string, path: string, size: number) => Promise<void>;
    on_download_folder: (username: string, files: FileDto[]) => Promise<void>;
  } = $props();

  let username = $state('');
  let busyFolder = $state<string | null>(null);

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (!username.trim()) return;
    await on_browse(username.trim());
  }

  async function loadFolder(folder: FolderDto) {
    if (!browse) return;
    busyFolder = folder.path;
    try {
      await on_load_folder(browse.username, folder.path);
    } finally {
      busyFolder = null;
    }
  }

  function totalFiles(folder: FolderDto): number {
    return folder.files.length;
  }
</script>

<section class="view">
  <header class="view-head">
    <div>
      <p class="eyebrow">{t('navBrowse')}</p>
      <h1>{t('browseTitle')}</h1>
    </div>
  </header>

  <form class="browse-form" onsubmit={submit}>
    <label class="field grow">
      <span>{t('browseUsername')}</span>
      <input type="text" bind:value={username} autocomplete="off" required />
    </label>
    <button class="primary" type="submit" disabled={loading} aria-busy={loading}>{t('browseSubmit')}</button>
  </form>

  {#if error}
    <div class="banner error" role="alert">{error}</div>
  {/if}

  <div class="browse-panel">
    {#if loading}
      <div class="state" aria-live="polite"><span class="pulse" aria-hidden="true"></span>{t('browseLoading')}</div>
    {:else if !browse}
      <div class="state">
        <strong>{t('browseTitle')}</strong>
        <p>{t('browseEmptyHint')}</p>
      </div>
    {:else if browse.folders.length === 0}
      <div class="state">
        <strong>{t('browseEmpty')}</strong>
        <p>{t('browseEmptyHint')}</p>
      </div>
    {:else}
      <div class="browse-list">
        {#each browse.folders as folder (folder.path)}
          <details class="folder" open>
            <summary>
              <span class="folder-name">{folder.path}</span>
              <span class="folder-meta">{totalFiles(folder)}</span>
            </summary>
            <div class="folder-actions">
              <button type="button" class="ghost" disabled={busyFolder === folder.path} onclick={() => void loadFolder(folder)}>
                {busyFolder === folder.path ? t('loading') : t('browseActionOpen')}
              </button>
              <button type="button" class="ghost" disabled={folder.files.length === 0} onclick={() => void on_download_folder(browse.username, folder.files)}>
                {t('downloadFolder')}
              </button>
            </div>
            {#if folder.files.length === 0}
              <p class="empty-folder">{t('browseFolderEmpty')}</p>
            {:else}
              <ul class="file-list">
                {#each folder.files as file (file.path)}
                  <li>
                    <div class="file-main">
                      <span class="file-path">{file.path}</span>
                      <span class="file-meta">
                        {formatBytes(file.size)} · {file.format ?? '—'} · {formatBitrate(file.bitrate)} · {formatDuration(file.duration)}
                      </span>
                    </div>
                    <button type="button" class="ghost small" onclick={() => void on_download_file(browse.username, file.path, file.size)}>
                      {t('download')}
                    </button>
                  </li>
                {/each}
              </ul>
            {/if}
          </details>
        {/each}
      </div>
    {/if}
  </div>
</section>

<style>
  .browse-form {
    display: flex;
    align-items: flex-end;
    gap: 0.7rem;
    padding: 0.9rem;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
  }
  .field { flex: 1; display: flex; flex-direction: column; gap: 0.3rem; }
  .field span {
    font: 600 0.65rem/1.2 var(--font-body);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--muted);
  }
  .browse-panel {
    flex: 1;
    min-height: 0;
    overflow: auto;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
  }
  .state {
    min-height: 10rem;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 0.4rem;
    padding: 2rem;
    color: var(--muted);
    text-align: center;
  }
  .state strong { color: var(--text); font: 600 1rem/1.3 var(--font-display); }
  .state p { margin: 0; font-size: 0.85rem; }
  .pulse {
    width: 0.55rem;
    height: 0.55rem;
    border-radius: 50%;
    background: var(--accent);
  }
  .browse-list { display: flex; flex-direction: column; }
  .folder { border-bottom: 1px solid var(--line); }
  .folder:last-child { border-bottom: 0; }
  summary {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    padding: 0.7rem 0.9rem;
    cursor: pointer;
    font: 600 0.86rem/1.3 var(--font-body);
    color: var(--text);
  }
  .folder-meta { font: 0.7rem/1 var(--font-mono); color: var(--muted); }
  .folder-actions {
    display: flex;
    gap: 0.4rem;
    padding: 0 0.9rem 0.45rem 1.8rem;
  }
  .empty-folder { margin: 0; padding: 0.4rem 1.8rem 0.9rem; font-size: 0.8rem; color: var(--muted); }
  .file-list { list-style: none; margin: 0; padding: 0 0.9rem 0.7rem 1.8rem; }
  .file-list li {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    padding: 0.38rem 0;
    border-top: 1px solid color-mix(in srgb, var(--line) 65%, transparent);
  }
  .file-main { display: flex; flex-direction: column; gap: 0.1rem; min-width: 0; }
  .file-path {
    font: 0.82rem/1.2 var(--font-body);
    color: var(--text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .file-meta { font: 0.7rem/1.2 var(--font-mono); color: var(--muted); }
  .small { padding: 0.3rem 0.6rem; font-size: 0.72rem; }
</style>
