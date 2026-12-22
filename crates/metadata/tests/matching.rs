use crateseek_metadata::{
    DURATION_TOLERANCE_SECS, MATCH_THRESHOLD, TrackCandidate, TrackQuery, match_track,
    normalize_artist, normalize_text, normalize_title, parse_filename, similarity,
};

type ParseCase<'a> = (
    &'a str,
    Option<&'a str>,
    &'a str,
    Option<&'a str>,
    Option<u32>,
    Option<&'a str>,
    Option<&'a str>,
);

#[rustfmt::skip]
const PARSE_CASES: &[ParseCase] = &[
    ("Artist - Title.mp3", Some("Artist"), "Title", None, None, None, Some("mp3")),
    ("01. Artist - Title.mp3", Some("Artist"), "Title", None, Some(1), None, Some("mp3")),
    ("01 - Artist - Title.flac", Some("Artist"), "Title", None, Some(1), None, Some("flac")),
    ("Artist - 01 - Title.mp3", Some("Artist"), "Title", None, Some(1), None, Some("mp3")),
    ("Artist_-_Title.wav", Some("Artist"), "Title", None, None, None, Some("wav")),
    ("Artist \u{2013} Title.mp3", Some("Artist"), "Title", None, None, None, Some("mp3")),
    ("Artist \u{2014} Title.mp3", Some("Artist"), "Title", None, None, None, Some("mp3")),
    ("Artist \u{2013} Title", Some("Artist"), "Title", None, None, None, None),
    ("Artist - Title (Original Mix).mp3", Some("Artist"), "Title (Original Mix)", None, None, Some("Original Mix"), Some("mp3")),
    ("Artist - Title (Extended Remix).flac", Some("Artist"), "Title (Extended Remix)", None, None, Some("Extended Remix"), Some("flac")),
    ("Artist - Title (John Doe Remix).ogg", Some("Artist"), "Title (John Doe Remix)", None, None, Some("John Doe Remix"), Some("ogg")),
    ("Artist feat. Guest - Title.mp3", Some("Artist feat. Guest"), "Title", None, None, None, Some("mp3")),
    ("Artist ft. Guest - Title.mp3", Some("Artist ft. Guest"), "Title", None, None, None, Some("mp3")),
    ("Artist featuring Guest - Title.mp3", Some("Artist featuring Guest"), "Title", None, None, None, Some("mp3")),
    ("Song Title.mp3", None, "Song Title", None, None, None, Some("mp3")),
    ("Song Title", None, "Song Title", None, None, None, None),
    ("01. Song Title.mp3", None, "Song Title", None, Some(1), None, Some("mp3")),
    ("01 - Song Title.mp3", None, "Song Title", None, Some(1), None, Some("mp3")),
    ("01 Artist - Title.mp3", Some("Artist"), "Title", None, Some(1), None, Some("mp3")),
    ("01.Artist - Title.mp3", Some("Artist"), "Title", None, Some(1), None, Some("mp3")),
    ("Artist - Title - Original Mix.mp3", Some("Artist"), "Title - Original Mix", None, None, Some("Original Mix"), Some("mp3")),
    ("Artist - Title [Dub Mix].mp3", Some("Artist"), "Title [Dub Mix]", None, None, Some("Dub Mix"), Some("mp3")),
    ("09. Artist - Title (feat. Guest).mp3", Some("Artist"), "Title (feat. Guest)", None, Some(9), None, Some("mp3")),
    ("Artist - 12 - Title (Club Mix).mp3", Some("Artist"), "Title (Club Mix)", None, Some(12), Some("Club Mix"), Some("mp3")),
    ("/music/Album/Artist - Title.mp3", Some("Artist"), "Title", Some("Album"), None, None, Some("mp3")),
    ("C:\\Music\\Album\\01. Artist - Title.mp3", Some("Artist"), "Title", Some("Album"), Some(1), None, Some("mp3")),
    ("Album/Artist - Title.flac", Some("Artist"), "Title", Some("Album"), None, None, Some("flac")),
    ("Artist - Title.MP3", Some("Artist"), "Title", None, None, None, Some("mp3")),
    ("AC_DC_-_Back_In_Black.mp3", Some("AC DC"), "Back In Black", None, None, None, Some("mp3")),
    ("Artist - 01 - Title (Radio Edit).mp3", Some("Artist"), "Title (Radio Edit)", None, Some(1), Some("Radio Edit"), Some("mp3")),
    ("Artist - Title (2001 Remaster).mp3", Some("Artist"), "Title (2001 Remaster)", None, None, None, Some("mp3")),
    ("99 Problems.mp3", None, "99 Problems", None, None, None, Some("mp3")),
    ("Artist - Title (Album Version).mp3", Some("Artist"), "Title (Album Version)", None, None, Some("Album Version"), Some("mp3")),
    ("Bj\u{f6}rk - J\u{f3}ga.mp3", Some("Bj\u{f6}rk"), "J\u{f3}ga", None, None, None, Some("mp3")),
    ("Artist - Title (Original Mix) [WEB].mp3", Some("Artist"), "Title (Original Mix) [WEB]", None, None, Some("Original Mix"), Some("mp3")),
    ("Artist - Title (Live).mp3", Some("Artist"), "Title (Live)", None, None, None, Some("mp3")),
    ("/music/Album/Artist - Title", Some("Artist"), "Title", Some("Album"), None, None, None),
    ("Artist - Title (Dave Clarke Remix).mp3", Some("Artist"), "Title (Dave Clarke Remix)", None, None, Some("Dave Clarke Remix"), Some("mp3")),
    ("Artist - Title [Original Mix].mp3", Some("Artist"), "Title [Original Mix]", None, None, Some("Original Mix"), Some("mp3")),
];

#[test]
fn parses_real_world_filename_shapes() {
    assert!(PARSE_CASES.len() >= 30);
    for &(input, artist, title, album, track, mix, ext) in PARSE_CASES {
        let parsed = parse_filename(input);
        assert_eq!(parsed.artist.as_deref(), artist, "artist for {input}");
        assert_eq!(parsed.title, title, "title for {input}");
        assert_eq!(parsed.album.as_deref(), album, "album for {input}");
        assert_eq!(parsed.track_number, track, "track for {input}");
        assert_eq!(parsed.mix.as_deref(), mix, "mix for {input}");
        assert_eq!(parsed.extension.as_deref(), ext, "ext for {input}");
    }
}

#[test]
fn normalizes_text_and_preserves_mix_names() {
    assert_eq!(normalize_text("Caf\u{e9}"), "cafe");
    assert_eq!(normalize_text("Beyonc\u{e9}"), "beyonce");
    assert_eq!(normalize_artist("Don't Stop"), "dont stop");
    assert_eq!(normalize_text("Rock & Roll"), "rock and roll");
    assert_eq!(normalize_text("01. Artist - Title"), "artist title");
    assert_eq!(normalize_artist("Artist feat. Guest"), "artist");
    assert_eq!(normalize_title("Artist ft. Guest"), "artist");
    assert_eq!(normalize_title("Song (feat. Guest)"), "song");
    assert_eq!(
        normalize_title("Song (feat. Guest) (Original Mix)"),
        "song original mix"
    );
    assert_eq!(
        normalize_title("Track (Original Mix)"),
        "track original mix"
    );
    assert_eq!(
        normalize_title("Track (Extended Remix)"),
        "track extended remix"
    );
    assert_ne!(
        normalize_title("Track (Original Mix)"),
        normalize_title("Track (Club Mix)")
    );
    assert_eq!(
        normalize_text("  Multiple___spaces -- here  "),
        "multiple spaces here"
    );
}

#[test]
fn similarity_is_bounded_and_deterministic() {
    assert_eq!(similarity("Caf\u{e9}", "cafe"), 1.0);
    assert_eq!(similarity("Same Title", "same title!"), 1.0);
    assert_eq!(similarity("", "something"), 0.0);
    assert_eq!(similarity("", ""), 1.0);
    let close = similarity("Bohemian Rhapsody", "Bohemian Rapsody");
    assert!(close > 0.7, "close score {close}");
    let far = similarity("Completely Different Song", "Another Track");
    assert!(far < 0.4, "far score {far}");
    assert_eq!(
        similarity("Some Song", "Some Other Song"),
        similarity("Some Song", "Some Other Song")
    );
    assert!((0.0..=1.0).contains(&far));
    assert!((0.0..=1.0).contains(&close));
}

fn candidate(
    id: &str,
    title: &str,
    artist: &str,
    duration: Option<u32>,
    isrc: Option<&str>,
) -> TrackCandidate {
    TrackCandidate {
        provider: "test".to_string(),
        track_id: id.to_string(),
        title: title.to_string(),
        artist: artist.to_string(),
        album: None,
        duration_secs: duration,
        isrc: isrc.map(ToOwned::to_owned),
        preview_url: None,
        store_url: None,
    }
}

fn query(
    title: &str,
    artist: Option<&str>,
    duration: Option<u32>,
    isrc: Option<&str>,
) -> TrackQuery {
    TrackQuery {
        artist: artist.map(ToOwned::to_owned),
        title: title.to_string(),
        album: None,
        duration_secs: duration,
        isrc: isrc.map(ToOwned::to_owned),
    }
}

#[test]
fn isrc_exact_case_insensitive_wins_first() {
    let q = query(
        "Unrelated Title",
        Some("Nobody"),
        Some(200),
        Some("usabc1234567"),
    );
    let by_isrc = candidate(
        "isrc",
        "Completely Different",
        "Someone Else",
        Some(400),
        Some("USABC1234567"),
    );
    let exact = candidate("exact", "Unrelated Title", "Nobody", Some(200), None);
    let result = match_track(&q, &[by_isrc, exact]).expect("match");
    assert!(result.matched_by_isrc);
    assert_eq!(result.candidate.track_id, "isrc");
    assert_eq!(result.score, 1.0);
}

#[test]
fn fuzzy_match_uses_threshold_and_best_candidate() {
    let q = query("Bohemian Rhapsody", Some("Queen"), Some(355), None);
    let weak = candidate(
        "weak",
        "Bohemian Rhapsody",
        "Some Tribute Band",
        Some(355),
        None,
    );
    let typo = candidate("typo", "Bohemian Rapsody", "Queen", Some(356), None);
    let exact = candidate("exact", "Bohemian Rhapsody", "Queen", Some(355), None);
    let result = match_track(&q, &[weak, typo, exact]).expect("match");
    assert_eq!(result.candidate.track_id, "exact");
    assert!(!result.matched_by_isrc);
    assert!(result.score >= MATCH_THRESHOLD);

    let mismatch = match_track(
        &q,
        &[candidate(
            "bad",
            "Another Track",
            "Different Artist",
            Some(355),
            None,
        )],
    );
    assert!(mismatch.is_none());
    assert!(match_track(&q, &[]).is_none());
}

#[test]
fn fuzzy_match_handles_missing_artist_and_mix_names() {
    let q = query("Strobe", None, None, None);
    let result =
        match_track(&q, &[candidate("s", "Strobe", "deadmau5", None, None)]).expect("match");
    assert_eq!(result.candidate.track_id, "s");

    let with_artist = query("Strobe", Some("deadmau5"), None, None);
    let mix_only = candidate("mix", "Strobe (Original Mix)", "deadmau5", None, None);
    assert!(match_track(&with_artist, &[mix_only]).is_none());
}

#[test]
fn duration_tolerance_filters_candidates() {
    assert_eq!(DURATION_TOLERANCE_SECS, 3);
    let q = query("Exact Song", Some("Exact Artist"), Some(200), None);
    let within = candidate("within", "Exact Song", "Exact Artist", Some(203), None);
    let earlier = candidate("earlier", "Exact Song", "Exact Artist", Some(197), None);
    let outside = candidate("outside", "Exact Song", "Exact Artist", Some(204), None);
    let missing = candidate("missing", "Exact Song", "Exact Artist", None, None);

    assert_eq!(
        match_track(&q, &[within])
            .expect("match")
            .candidate
            .track_id,
        "within"
    );
    assert_eq!(
        match_track(&q, &[earlier])
            .expect("match")
            .candidate
            .track_id,
        "earlier"
    );
    assert!(match_track(&q, std::slice::from_ref(&outside)).is_none());
    assert_eq!(
        match_track(&q, &[missing])
            .expect("match")
            .candidate
            .track_id,
        "missing"
    );

    let no_query_duration = query("Exact Song", Some("Exact Artist"), None, None);
    assert_eq!(
        match_track(&no_query_duration, &[outside])
            .expect("match")
            .candidate
            .track_id,
        "outside"
    );
}

#[test]
fn normalizers_strip_audio_extensions() {
    assert_eq!(normalize_text("Song.mp3"), "song");
    assert_eq!(normalize_artist("Artist.FLAC"), "artist");
    assert_eq!(normalize_title("Track.WaV"), "track");
    assert_eq!(
        normalize_title("Title (Original Mix).MP3"),
        "title original mix"
    );
    assert_eq!(
        normalize_title("Title (Club Remix).ogg"),
        "title club remix"
    );
    assert_eq!(normalize_title("Caf\u{e9}.flac"), "cafe");
    assert_eq!(normalize_title("Don't Stop.m4a"), "dont stop");
    assert_eq!(normalize_title("01. Artist - Title.opus"), "artist title");
    for ext in [
        "mp3", "flac", "wav", "ogg", "m4a", "aac", "opus", "wma", "aiff", "aif", "ape", "wv", "mp4",
    ] {
        assert_eq!(normalize_title(&format!("Song.{ext}")), "song", "ext {ext}");
        assert_eq!(
            normalize_title(&format!("Song.{}", ext.to_ascii_uppercase())),
            "song",
            "upper ext {ext}"
        );
    }
    assert_eq!(normalize_title("Mr. Brightside"), "mr brightside");
    assert_eq!(
        normalize_title("Track (Extended Remix)"),
        "track extended remix"
    );
}
