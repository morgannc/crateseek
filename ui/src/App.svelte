<script lang="ts">
  import { onMount } from 'svelte';
  import type { UnlistenFn } from '@tauri-apps/api/event';
  import {
    addWishlistFromSearch, bootstrap, browseFolder, browseUser, connect, disconnect, downloadFolder,
    enqueueDownload, listSharedFiles, listTransfers, onBackendEvents, openTransferFile, pauseTransfer,
    playerPlayTransfer, resumeTransfer, retryTransfer, cancelTransfer, revealTransferFile, saveSettings,
    scanShares, startSearch, stopSearch, translateError, unlockAccount,
  } from './lib/ipc';
  import type {
    BackendEvent, Bootstrap, BrowseSharesDto, FileDto, GenreDto, ScanReportDto, SearchDeltaDto,
    SearchFiltersDto, SearchTabDto, SettingsInput, SettingsView as SettingsData, ShareFileDto, TransferDto,
  } from './lib/ipc';
  import { initLocale, t, type TranslationKey } from './lib/i18n.svelte';
  import { initTheme } from './lib/theme.svelte';
  import SearchView from './lib/views/SearchView.svelte';
  import TransfersView from './lib/views/TransfersView.svelte';
  import BrowseView from './lib/views/BrowseView.svelte';
  import LibraryView from './lib/views/LibraryView.svelte';
  import NewsView from './lib/views/NewsView.svelte';
  import PlaylistsView from './lib/views/PlaylistsView.svelte';
  import WishlistView from './lib/views/WishlistView.svelte';
  import FollowingView from './lib/views/FollowingView.svelte';
  import SettingsView from './lib/views/SettingsView.svelte';
  import Wizard from './lib/views/Wizard.svelte';
  import Sidebar from './lib/components/Sidebar.svelte';
  import StatusBar from './lib/components/StatusBar.svelte';
  import PasswordPrompt from './lib/components/PasswordPrompt.svelte';
  import { requiresPasswordPrompt } from './lib/password';
  import { splitSearchPath } from './lib/search-path';

  type ViewName = 'search' | 'transfers' | 'browse' | 'library' | 'news' | 'playlists' | 'wishlist' | 'following' | 'settings';

  let view = $state<ViewName>('search');
  let settings = $state<SettingsData | null>(null);
  let searches = $state<SearchTabDto[]>([]);
  let transfers = $state<TransferDto[]>([]);
  let sharedFiles = $state<ShareFileDto[]>([]);
  let genres = $state<GenreDto[]>([]);
  let searchPrefill = $state('');
  let connected = $state(false);
  let initialLoading = $state(true);
  let initialError = $state<string | null>(null);
  let globalError = $state<string | null>(null);
  let notice = $state<string | null>(null);
  let activeSearch = $state<number | null>(null);
  let searchBusy = $state(false);
  let searchError = $state<string | null>(null);
  let browse = $state<BrowseSharesDto | null>(null);
  let browseLoading = $state(false);
  let browseError = $state<string | null>(null);
  let transfersLoaded = $state(false);
  let transfersError = $state<string | null>(null);
  let libraryLoading = $state(false);
  let libraryError = $state<string | null>(null);
  let scanReport = $state<ScanReportDto | null>(null);
  let settingsSaving = $state(false);
  let settingsError = $state<string | null>(null);
  let settingsSaved = $state(false);
  let wizardBusy = $state(false);
  let wizardError = $state<string | null>(null);
  let passwordPromptOpen = $state(false);
  let passwordBusy = $state(false);
  let passwordError = $state<string | null>(null);
  let connectAfterUnlock = $state(false);
  let followsRevision = $state(0);
  let analysisRevision = $state(0);
  let unlisten: UnlistenFn | undefined;

  function applyBootstrap(data: Bootstrap): void {
    settings = data.settings;
    searches = data.searches;
    transfers = data.transfers;
    sharedFiles = data.shared_files;
    genres = data.genres;
    connected = data.connected;
    if (data.settings.password_available) passwordPromptOpen = false;
    else if (requiresPasswordPrompt(data.settings)) passwordPromptOpen = true;
    if (activeSearch === null || !data.searches.some((tab) => tab.id === activeSearch)) activeSearch = data.searches[0]?.id ?? null;
  }

  async function loadBootstrap(): Promise<void> {
    initialLoading = true;
    initialError = null;
    try { applyBootstrap(await bootstrap()); }
    catch (error) { initialError = translateError(error); }
    finally { initialLoading = false; }
  }

  function applyDelta(delta: SearchDeltaDto): void {
    searches = searches.map((tab) =>
      tab.id === delta.search_id
        ? { ...tab, results: [...tab.results, ...delta.added], result_count: delta.result_count, truncated: delta.truncated }
        : tab,
    );
  }

  function handleEvents(events: BackendEvent[]): void {
    for (const event of events) {
      if (event.search_delta) applyDelta(event.search_delta);
      if (event.transfers) { transfers = event.transfers; transfersLoaded = true; }
      if (event.browse) { browse = event.browse; browseLoading = false; browseError = null; }
      if (event.folder_contents && browse && event.folder_contents.username === browse.username) {
        const contents = event.folder_contents;
        const folders = [...browse.folders];
        for (const incoming of contents.folders) {
          const index = folders.findIndex((folder) => folder.path === incoming.path);
          if (index >= 0) folders[index] = incoming; else folders.push(incoming);
        }
        browse = { ...browse, folders };
        browseLoading = false;
      }
      if (event.connected !== undefined && event.connected !== null) connected = event.connected;
      if (event.follows_new && event.follows_new.length > 0) followsRevision += 1;
      if (event.analysis_updated) analysisRevision += 1;
      if (event.kind === 'error' && event.message) {
        const message = translateError({ code: 'BACKEND_EVENT', message: event.message });
        globalError = message; browseLoading = false; browseError = message;
      }
    }
  }

  onMount(() => {
    initLocale();
    initTheme();
    void (async () => {
      await loadBootstrap();
      try { unlisten = await onBackendEvents(handleEvents); }
      catch (error) { globalError = translateError(error); }
    })();
    return () => unlisten?.();
  });

  async function loadTransfers(): Promise<void> {
    transfersLoaded = false;
    transfersError = null;
    try { transfers = await listTransfers(); }
    catch (error) { transfersError = translateError(error); }
    finally { transfersLoaded = true; }
  }

  function navigate(next: ViewName): void {
    view = next;
    if (next === 'transfers') void loadTransfers();
  }

  async function handleConnect(): Promise<void> {
    globalError = null;
    if (!connected && settings && !settings.password_available) {
      connectAfterUnlock = true;
      passwordError = null;
      passwordPromptOpen = true;
      return;
    }
    try { if (connected) await disconnect(); else await connect(); }
    catch (error) { globalError = translateError(error); }
  }

  function dismissPasswordPrompt(): void {
    if (passwordBusy) return;
    passwordPromptOpen = false; passwordError = null; connectAfterUnlock = false;
  }

  async function handleUnlock(password: string): Promise<void> {
    passwordBusy = true;
    passwordError = null;
    try {
      const saved = await unlockAccount(password);
      if (settings) settings = { ...settings, password_available: true, password_saved: saved };
      passwordPromptOpen = false;
      const shouldConnect = connectAfterUnlock;
      connectAfterUnlock = false;
      if (shouldConnect) {
        try { await connect(); }
        catch (error) { globalError = translateError(error); }
      }
    } catch (error) { passwordError = translateError(error); }
    finally { passwordBusy = false; }
  }

  async function handleStartSearch(filters: SearchFiltersDto): Promise<void> {
    searchBusy = true;
    searchError = null;
    try {
      const tab = await startSearch(filters);
      searches = [tab, ...searches.filter((existing) => existing.id !== tab.id)];
      activeSearch = tab.id;
    } catch (error) { searchError = translateError(error); }
    finally { searchBusy = false; }
  }

  async function handleStopSearch(id: number): Promise<void> {
    searchError = null;
    try {
      await stopSearch(id);
      searches = searches.map((tab) => (tab.id === id ? { ...tab, stopped: true } : tab));
    } catch (error) { searchError = translateError(error); }
  }

  async function handleDownload(username: string, path: string, size: number): Promise<void> {
    globalError = null;
    try {
      await enqueueDownload(username, path, size);
      notice = `${t('download')}: ${path.split(/[\\/]/).pop() ?? path}`;
    } catch (error) { globalError = translateError(error); }
  }

  async function handleBrowseUser(username: string): Promise<void> {
    view = 'browse';
    browse = null;
    browseError = null;
    browseLoading = true;
    try { await browseUser(username); }
    catch (error) { browseError = translateError(error); browseLoading = false; }
  }

  async function handleAddWishlistFromSearch(path: string): Promise<void> {
    globalError = null;
    try {
      await addWishlistFromSearch(path);
      notice = t('wishlistAddedFromSearch', { path: splitSearchPath(path).file || path });
    } catch (error) { globalError = translateError(error); }
  }

  function handleSearchFromNews(query: string): void { searchPrefill = query; view = 'search'; }

  async function handleLoadFolder(username: string, folder: string): Promise<void> {
    browseError = null;
    try { await browseFolder(username, folder); }
    catch (error) { browseError = translateError(error); }
  }

  async function handleDownloadFolder(username: string, files: FileDto[]): Promise<void> {
    globalError = null;
    try {
      await downloadFolder(username, files.map((file) => ({ path: file.path, size: file.size })));
      notice = `${t('downloadFolder')}: ${files.length}`;
    } catch (error) { globalError = translateError(error); }
  }

  async function transferAction(action: (id: number) => Promise<unknown>, id: number, messageKey?: TranslationKey): Promise<void> {
    globalError = null;
    try { await action(id); if (messageKey) notice = t(messageKey); }
    catch (error) { globalError = translateError(error); }
  }

  async function handleRescan(): Promise<void> {
    libraryLoading = true;
    libraryError = null;
    try {
      scanReport = await scanShares();
      sharedFiles = await listSharedFiles();
    } catch (error) { libraryError = translateError(error); }
    finally { libraryLoading = false; }
  }

  async function handleSaveSettings(input: SettingsInput): Promise<void> {
    settingsSaving = true;
    settingsError = null;
    settingsSaved = false;
    try {
      applyBootstrap(await saveSettings(input));
      settingsSaved = true;
      notice = t('settingsSaved');
      if (view === 'search') sharedFiles = await listSharedFiles();
    } catch (error) { settingsError = translateError(error); }
    finally { settingsSaving = false; }
  }

  async function handleWizardFinish(input: SettingsInput): Promise<void> {
    wizardBusy = true;
    wizardError = null;
    try {
      applyBootstrap(await saveSettings(input));
      settingsSaved = true;
    } catch (error) { wizardError = translateError(error); }
    finally { wizardBusy = false; }
  }
</script>

{#if initialLoading}
  <main class="boot-screen" role="status" aria-live="polite" aria-busy="true">
    <div class="boot-mark" aria-hidden="true"><span></span><span></span><span></span><span></span></div>
    <strong>{t('appName')}</strong>
    <p>{t('loading')}</p>
  </main>
{:else if initialError}
  <main class="boot-screen error">
    <strong>{t('errorPrefix')}</strong>
    <p role="alert">{initialError}</p>
    <button type="button" class="primary" onclick={() => void loadBootstrap()}>{t('retry')}</button>
  </main>
{:else if settings && !settings.first_run_complete}
  <Wizard settings={settings} busy={wizardBusy} error={wizardError} on_finish={handleWizardFinish} />
{:else if settings}
  <div class="app-shell">
    <Sidebar {view} {settings} on_navigate={navigate} />

    <div class="workspace">
      <div class="top-banners">
        {#if globalError}
          <div class="banner error" role="alert">
            <span>{globalError}</span>
            <button type="button" class="ghost tiny" onclick={() => (globalError = null)}>{t('dismiss')}</button>
          </div>
        {/if}
        {#if notice}
          <div class="banner ok" role="status">
            <span>{notice}</span>
            <button type="button" class="ghost tiny" onclick={() => (notice = null)}>{t('dismiss')}</button>
          </div>
        {/if}
      </div>

      <main class="content">
        {#if view === 'search'}
          <SearchView
            {searches}
            {genres} prefill={searchPrefill}
            active_id={activeSearch}
            busy={searchBusy}
            error={searchError}
            on_start={handleStartSearch}
            on_stop={handleStopSearch}
            on_select={(id) => (activeSearch = id)}
            on_download={handleDownload}
            on_browse={handleBrowseUser}
            on_add_wishlist={handleAddWishlistFromSearch}
          />
        {:else if view === 'transfers'}
          <TransfersView
            {transfers}
            error={transfersError ?? globalError}
            loading={!transfersLoaded}
            on_pause={(id) => void transferAction(pauseTransfer, id)}
            on_resume={(id) => void transferAction(resumeTransfer, id)}
            on_retry={(id) => void transferAction(retryTransfer, id)}
            on_cancel={(id) => void transferAction(cancelTransfer, id)}
            on_play={(id) => void transferAction(playerPlayTransfer, id, 'transferPlaying')}
            on_open_file={(id) => void transferAction(openTransferFile, id, 'transferOpened')}
            on_reveal_file={(id) => void transferAction(revealTransferFile, id, 'transferRevealed')}
          />
        {:else if view === 'browse'}
          <BrowseView
            {browse}
            loading={browseLoading}
            error={browseError}
            on_browse={handleBrowseUser}
            on_load_folder={handleLoadFolder}
            on_download_file={handleDownload}
            on_download_folder={handleDownloadFolder}
          />
        {:else if view === 'library'}
          <LibraryView
            files={sharedFiles}
            loading={initialLoading}
            scanning={libraryLoading}
            error={libraryError}
            report={scanReport}
            revision={analysisRevision}
            on_rescan={handleRescan}
          />
        {:else if view === 'settings'}
          <SettingsView
            {settings}
            saving={settingsSaving}
            error={settingsError}
            saved={settingsSaved}
            on_save={handleSaveSettings}
          />
        {:else if view === 'news'}
          <NewsView {genres} on_search={handleSearchFromNews} />
        {:else if view === 'playlists'}
          <PlaylistsView {settings} {sharedFiles} {transfers} />
        {:else if view === 'wishlist'}
          <WishlistView {transfers} on_search={handleSearchFromNews} />
        {:else if view === 'following'}
          <FollowingView revision={followsRevision} />
        {/if}
      </main>

      <StatusBar {connected} on_connect={() => void handleConnect()} />
    </div>
  </div>

  {#if passwordPromptOpen}
    <PasswordPrompt
      username={settings.username}
      busy={passwordBusy}
      error={passwordError}
      on_submit={handleUnlock}
      on_dismiss={dismissPasswordPrompt}
    />
  {/if}
{/if}
