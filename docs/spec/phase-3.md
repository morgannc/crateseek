# Phase 3: metadata, covers, news, genres
## Providers
`MetadataProvider` trait: search_track, cover, preview_url, genres, new_releases, artist_releases
(each optional, declare capabilities). Deezer public API, iTunes Search, MusicBrainz,
Cover Art Archive, user RSS/Atom feeds.
- Read current official docs and terms first; per provider rate limiter (MusicBrainz: 1 req/s),
  identifying User-Agent, disk cache with TTL (news 6 h, metadata 30 d), offline fallback.
- Deezer editorial releases may return empty: fall back to another source.
- No scraping, no borrowed client IDs. No Spotify or Beatport API.
## Matching
Normalize artist and title (case, accents, "feat.", track numbers, extensions; keep mix/remix name).
Match by ISRC when present, else fuzzy score with duration tolerance 3 s. Below threshold: no match.
Never overwrite user tags.
## News
Cover grid: title, artist, label, date, genre. Filters: genre, source, period.
"Search on Soulseek" pre-fills the normalized query. Official store link.
## Genres
One mapping table from provider and tag genres to a local taxonomy. Filter search results
lazily (visible rows first), show "unknown" when unresolved.
Acceptance: recorded fixtures for every provider; matching tested on 30+ real-world filename shapes;
UI usable with all providers down.
