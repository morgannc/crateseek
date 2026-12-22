# Manual tests — real Soulseek network

Run these before releases with a dedicated test account. Never use a personal account or share private files.

## Account and first run
- [ ] First launch shows the wizard; Finish stays disabled until a share folder is entered.
- [ ] Wizard saves account, listen port, download folder and share folder; app opens on Search.
- [ ] With a working system keyring: quit and relaunch, hover/connect without typing the password again; Settings says the password is saved.
- [ ] With the keyring unavailable (lock it or run a session without a secret service): relaunch asks for the password again and Settings explains it is session-only.
- [ ] Invalid password shows `LOGIN_REJECTED` from the server and does not crash the app.
- [ ] Second login with the same nickname disconnects the first session cleanly.

## Sharing and library
- [ ] Settings: add a folder with MP3/FLAC/WAV files, save; Library shows files after scan with title/artist/album where tags exist, format, bitrate, duration and size.
- [ ] Rescan with no changes reports unchanged files and does not re-probe every file.
- [ ] Add, modify and delete one file; rescan reports added/updated/removed and Library matches.
- [ ] Browse a known public user with shares; folders and files load, "Load contents" refreshes a folder, download single file and whole folder enqueue transfers.
- [ ] Browse a user that shares nothing or is offline: loading ends in an empty/error state, UI stays responsive.

## Search
- [ ] Basic search returns results from several peers within a few seconds.
- [ ] Excluded words, format, min bitrate, min/max size and free-slot filters narrow results; excluded terms also go on the wire.
- [ ] Multiple searches open as tabs; Stop stops a tab from growing; History survives restart with counts.
- [ ] A very broad search stops at the configured cap (default 5000) and shows the cap notice; sorting all columns and scrolling with 5000+ results stays smooth.
- [ ] Right-click a result (Download, Browse user) and keyboard navigation (Tab, arrows, Home/End, Enter, ContextMenu/Shift+F10) work.

## Downloads and uploads
- [ ] Search → download a file; state moves queued → connecting → transferring → completed; checksum/hash matches a known-good copy (e.g. `sha256sum`).
- [ ] Download a whole folder: every file is queued and completes.
- [ ] Pause an active transfer, resume, and confirm the `.part` file resumes from its offset instead of starting over.
- [ ] Interrupt the network (disable adapter or block peer) mid-download; transfer becomes failed with a reason and keeps the partial offset. Retry resumes and completes with matching checksum.
- [ ] Cancel an active or queued transfer: row disappears and the `.part` file is removed.
- [ ] Restart the app mid-download: queued/paused/completed rows survive; interrupted active rows come back paused; resume completes.
- [ ] From a second client, search our share and download a file; upload state completes and bytes match.
- [ ] Upload slot limit: queue more downloads than slots from another client; excess requests receive a queue place and start only when a slot frees.
- [ ] Per-user block: add the peer to blocked users and retry; peer receives UploadDenied.
- [ ] Upload speed limit: set a low KB/s limit and observe throttled transfer.
- [ ] Path traversal attempts from a hostile client (`..\\..\\secret`, `/etc/passwd`, `folder\\..\\file`) receive UploadDenied and open no file connection.

## Network and distributed search
- [ ] Stay connected 30+ minutes with search/listening/transfers; connection status remains connected and no repeated errors appear.
- [ ] Embedded/distributed searches arrive (with debug logs) and are answered from our shares with matching file paths.
- [ ] Reconnect after network loss succeeds once (no tight retry loop) and searches/transfers work again.

## Metadata, news and genres
- [ ] News loads releases with cover thumbnails (cached after first view), title, artist, label, date and genre; genre/source/period filters narrow the grid and reset it.
- [ ] "Open store" opens the official https store page in the system browser; invalid external URLs are rejected.
- [ ] "Search on Soulseek" switches to Search with the normalized artist + title pre-filled.
- [ ] Add an RSS or Atom feed URL in Settings and save; News shows its items (source "Feeds") after reload and respects the 6 h cache.
- [ ] Block network access / run offline after a cached News load: News still shows cached releases; with an empty cache it shows the empty/error state with Retry and the rest of the UI stays usable.
- [ ] Search results resolve genre lazily for visible rows; genre column shows canonical labels or Unknown; filtering by a genre keeps unresolved rows visible until resolved and still works when metadata providers are unreachable (Unknown).
- [ ] Settings feed URL validation rejects non-http(s), overlong and too many entries.

## Playlists, wishlist, follows and player
- [ ] Create/rename/reorder/delete a playlist, add a local audio file and a completed download, click Play, and export M3U8; open the export to confirm entries and relative paths resolve from its folder.
- [ ] Add a wishlist item (artist/title, optional cover/note); click Search to prefill Soulseek; download a matching file with mockslsk and confirm the item is marked owned; non-matching downloads leave it unowned.
- [ ] Follow a MusicBrainz artist and label by MBID, a Deezer/iTunes artist ID; confirm label is only allowed for MusicBrainz; first check adds back catalogue without notifications, a second check with a new fixture release shows a new badge and OS notification (if desktop notifications are available); reload and confirm dedupe.
- [ ] With a provider preview available (News item / Deezer or iTunes release), click Play preview: audio streams from Rust, stops at 30 s, and the button is absent when no preview exists.
- [ ] Player queue: play playlist, pause/resume, next/previous, seek, volume; confirm state/position update in the bottom bar and errors show without crashing (headless/no audio device case reports error).
- [ ] Media keys: not wired in this phase (expected no global media-key response).

## Quality score, BPM and key
- [ ] Run a search and hover/read the score tooltip: confirm the heuristic disclaimer, format/bitrate, consistency, availability components and any inconsistency warning.
- [ ] Set a minimum score filter and confirm low-score results are excluded; sort by Score ascending/descending.
- [ ] With shared audio files, let the background analysis run; confirm BPM and key (musical + Camelot) appear in Library, source/confidence tooltips are visible, and Cancel/Start analysis controls work.
- [ ] Manually edit BPM/key on a Library row (including a file not yet analyzed); confirm source becomes manual and values persist after restart; invalid key/BPM is rejected.
- [ ] Verify provider BPM fallback when a file has no BPM tag and a matching provider track reports BPM (may require network; offline/timeout must fall back to local analysis).
- [ ] Accuracy limitations: synthetic tests cover clicks 70-180 and generated chords; real electronic/acoustic/live music accuracy is unverified and half/double tempo decisions may need manual correction.

## Appearance and accessibility
- [ ] Sidebar shows Search, Transfers, Browse, Library, News, Playlists, Following, Settings; Playlists/Following show empty states; News shows its grid or empty state.
- [ ] Every list view shows loading, empty and error states (try offline browse, empty transfers, empty library).
- [ ] Bottom bar shows idle player, connection state, tuner bars and Connect/Disconnect.
- [ ] Dark/light toggle persists; English/French toggle persists and every visible label updates, including wizard and settings.
- [ ] Keyboard-only run: reach sidebar, search form, table headers/rows, context menus, wizard and settings; visible focus rings everywhere.
- [ ] Window width 800px and mobile-ish narrow layout remain usable.
- [ ] System `prefers-reduced-motion` disables pulsing/tuner animations.

## Known intentional limits at this phase
- Playlists+Wishlist, Following, playback, quality score and BPM/key analysis are implemented; media keys are not wired. News uses public metadata APIs and user feeds without a built-in feed subscription list. Previews are capped at 30 s and buffered/cached in Rust. BPM/key accuracy verified on synthetic material only; background analysis is cooperatively low priority (single throttled worker, no OS nice level).
- Stored search result rows are not persisted across restarts; only search history metadata is kept.
- UPnP port mapping is not implemented; open the configured listen port manually if needed.
- Upload queue fairness is first-in-first-out by queue order.
