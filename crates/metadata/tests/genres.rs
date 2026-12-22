use crateseek_metadata::{Genre, map_genre, map_genres};
use std::collections::HashSet;

#[test]
fn taxonomy_has_unique_ids_and_round_trips_labels() {
    let taxonomy = Genre::taxonomy();
    assert_eq!(taxonomy.len(), 24);
    assert_eq!(taxonomy.len(), Genre::ALL.len());
    let mut ids = HashSet::new();
    for info in &taxonomy {
        assert!(ids.insert(info.id.clone()), "duplicate id {}", info.id);
        assert!(!info.label.is_empty());
    }
    for genre in Genre::ALL {
        assert!(!genre.id().is_empty());
        assert!(!genre.label().is_empty());
        assert_eq!(map_genre(genre.label()), genre);
        assert_eq!(map_genre(genre.id()), genre);
    }
}

#[test]
fn maps_common_provider_and_tag_aliases() {
    let cases = [
        ("Dance", Genre::Electronic),
        ("Electro", Genre::Electronic),
        ("Dance/Electro", Genre::Electronic),
        ("EDM", Genre::Electronic),
        ("Trip-Hop", Genre::Electronic),
        ("Électro", Genre::Electronic),
        ("Deep House", Genre::House),
        ("Tech House", Genre::House),
        ("Minimal Techno", Genre::Techno),
        ("Drum & Bass", Genre::DrumAndBass),
        ("DnB", Genre::DrumAndBass),
        ("Jungle", Genre::DrumAndBass),
        ("Ambient", Genre::Ambient),
        ("Chillout", Genre::Ambient),
        ("Rap", Genre::HipHop),
        ("Hip-Hop", Genre::HipHop),
        ("Trap", Genre::HipHop),
        ("R&B", Genre::Rnb),
        ("RnB", Genre::Rnb),
        ("Rhythm & Blues", Genre::Rnb),
        ("Neo Soul", Genre::Rnb),
        ("Smooth Jazz", Genre::Jazz),
        ("Bebop", Genre::Jazz),
        ("Delta Blues", Genre::Blues),
        ("Alternative", Genre::Rock),
        ("Indie", Genre::Rock),
        ("Hard Rock", Genre::Rock),
        ("Progressive Rock", Genre::Rock),
        ("Heavy Metal", Genre::Metal),
        ("Death Metal", Genre::Metal),
        ("Punk Rock", Genre::Punk),
        ("Synthpop", Genre::Pop),
        ("Singer-Songwriter", Genre::Folk),
        ("Bluegrass", Genre::Folk),
        ("Country", Genre::Country),
        ("Motown", Genre::Soul),
        ("Gospel", Genre::Soul),
        ("Electro Funk", Genre::Funk),
        ("Nu-Disco", Genre::Disco),
        ("Baroque", Genre::Classical),
        ("Roots Reggae", Genre::Reggae),
        ("Dancehall", Genre::Reggae),
        ("Reggaeton", Genre::Latin),
        ("Bossa Nova", Genre::Latin),
        ("Afrobeat", Genre::World),
        ("Bhangra", Genre::World),
        ("OST", Genre::Soundtrack),
        ("Film Score", Genre::Soundtrack),
        ("Video Game Music", Genre::Soundtrack),
        ("Original Soundtrack", Genre::Soundtrack),
        ("Unknown", Genre::Unknown),
    ];
    for (input, expected) in cases {
        assert_eq!(map_genre(input), expected, "mapping {input}");
    }
}

#[test]
fn unknown_strings_stay_unknown() {
    for input in [
        "",
        "   ",
        "Polka",
        "Something Unlisted",
        "Dancehall Dubstep Fusion",
    ] {
        assert_eq!(map_genre(input), Genre::Unknown, "input {input}");
    }
}

#[test]
fn map_genres_picks_most_frequent_known_genre() {
    let values = vec![
        "Unknown".to_string(),
        "House".to_string(),
        "Deep House".to_string(),
        "Rock".to_string(),
        "Polka".to_string(),
    ];
    assert_eq!(map_genres(&values), Genre::House);
    assert_eq!(map_genres(&[]), Genre::Unknown);
    assert_eq!(
        map_genres(&["Polka".to_string(), "Something".to_string()]),
        Genre::Unknown
    );
    let tied = vec!["Rock".to_string(), "Jazz".to_string()];
    assert_eq!(map_genres(&tied), Genre::Rock);
}
