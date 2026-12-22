<script lang="ts">
  import { onMount } from 'svelte';
  import { getNews, translateError, type GenreDto, type ReleaseDto } from '../ipc';
  import { t } from '../i18n.svelte';
  import { genreLabel, genreOptions } from '../genres';
  import { distinctSources, filterReleases, type NewsFilters } from '../news';
  import NewsCard from '../components/NewsCard.svelte';

  let {
    genres,
    on_search,
  }: {
    genres: GenreDto[];
    on_search: (query: string) => void;
  } = $props();

  let releases = $state<ReleaseDto[]>([]);
  let loading = $state(true);
  let error = $state<string | null>(null);
  let genre_filter = $state('all');
  let source_filter = $state('all');
  let period_filter = $state('all');

  let filters = $derived<NewsFilters>({
    genre: genre_filter,
    source: source_filter,
    period: period_filter,
  });
  let filtered = $derived(filterReleases(releases, filters, new Date()));
  let sources = $derived(distinctSources(releases));
  let genre_choices = $derived(genreOptions(genres, t('genreUnknown')));

  function sourceLabel(source: string): string {
    switch (source) {
      case 'deezer':
        return t('newsSourceDeezer');
      case 'itunes':
        return t('newsSourceItunes');
      case 'musicbrainz':
        return t('newsSourceMusicBrainz');
      case 'feed':
        return t('newsSourceFeed');
      case 'feeds':
        return t('newsSourceFeeds');
      case 'coverart':
        return t('newsSourceCoverArt');
      default:
        return source;
    }
  }

  async function load(): Promise<void> {
    loading = true;
    error = null;
    try {
      releases = await getNews();
    } catch (err) {
      error = translateError(err);
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void load();
  });
</script>

<section class="view">
  <header class="view-head">
    <div>
      <p class="eyebrow">{t('navNews')}</p>
      <h1>{t('newsTitle')}</h1>
    </div>
    {#if releases.length > 0}
      <div class="count-pill">{filtered.length}</div>
    {/if}
  </header>

  <div class="filters">
    <label class="field">
      <span>{t('newsFilterGenre')}</span>
      <select bind:value={genre_filter}>
        <option value="all">{t('filterAll')}</option>
        {#each genre_choices as option (option.id)}
          <option value={option.id}>{option.label}</option>
        {/each}
      </select>
    </label>
    <label class="field">
      <span>{t('newsFilterSource')}</span>
      <select bind:value={source_filter}>
        <option value="all">{t('filterAll')}</option>
        {#each sources as source (source)}
          <option value={source}>{sourceLabel(source)}</option>
        {/each}
      </select>
    </label>
    <label class="field">
      <span>{t('newsFilterPeriod')}</span>
      <select bind:value={period_filter}>
        <option value="all">{t('filterAll')}</option>
        <option value="7d">{t('newsPeriod7d')}</option>
        <option value="30d">{t('newsPeriod30d')}</option>
        <option value="90d">{t('newsPeriod90d')}</option>
        <option value="365d">{t('newsPeriod365d')}</option>
      </select>
    </label>
  </div>

  {#if error}
    <div class="banner error" role="alert">
      <span>{error}</span>
      <button type="button" class="ghost tiny" disabled={loading} onclick={() => void load()}>
        {t('retry')}
      </button>
    </div>
  {/if}

  {#if loading && releases.length === 0}
    <div class="state" aria-live="polite">
      <span class="pulse" aria-hidden="true"></span>
      <span>{t('newsLoading')}</span>
    </div>
  {:else if releases.length === 0}
    <div class="state" role={error ? 'alert' : undefined}>
      <strong>{error ? t('newsLoadError') : t('newsEmpty')}</strong>
      <p>{error ?? t('newsEmptyHint')}</p>
      <button type="button" class="ghost" onclick={() => void load()}>{t('retry')}</button>
    </div>
  {:else if filtered.length === 0}
    <div class="state">
      <strong>{t('newsNoMatches')}</strong>
      <p>{t('newsNoMatchesHint')}</p>
    </div>
  {:else}
    <div class="grid">
      {#each filtered as release (release.id)}
        <NewsCard
          {release}
          genre_label={genreLabel(release.genre, genres, t('genreUnknown'))}
          {on_search}
        />
      {/each}
    </div>
  {/if}
</section>

<style>
  .filters {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 0.7rem;
    padding: 0.9rem;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    background: var(--surface);
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    min-width: 9rem;
    flex: 1 1 10rem;
    max-width: 16rem;
  }
  .field span {
    font: 600 0.65rem/1.2 var(--font-body);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--muted);
  }
  .field select { width: 100%; }
  .state {
    flex: 1;
    min-height: 12rem;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 0.45rem;
    text-align: center;
    border: 1px dashed var(--line);
    border-radius: var(--radius);
    background: var(--surface);
    color: var(--muted);
    padding: 2rem;
  }
  .state strong { color: var(--text); font: 600 1.05rem/1.3 var(--font-display); }
  .state p { margin: 0; max-width: 32rem; font-size: 0.85rem; }
  .state .ghost { margin-top: 0.35rem; }
  .pulse {
    width: 0.55rem;
    height: 0.55rem;
    border-radius: 50%;
    background: var(--accent);
  }
  .grid {
    flex: 1;
    min-height: 0;
    overflow: auto;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(14.5rem, 1fr));
    gap: 0.85rem;
    align-content: start;
    padding-right: 0.2rem;
  }
</style>
