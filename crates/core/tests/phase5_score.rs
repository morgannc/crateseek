use crateseek_core::{
    LOSSLESS_FORMATS, QUALITY_DISCLAIMER, QUALITY_MAX_QUEUE, QUALITY_UPLOAD_SPEED_REFERENCE,
    QualitySignals, compute_quality_score, has_v0_marker, is_lossless,
};

fn signals<'a>(path: &'a str, format: Option<&'a str>, bitrate: Option<u32>) -> QualitySignals<'a> {
    QualitySignals {
        path,
        format,
        bitrate,
        size: 0,
        duration: None,
        free_slot: false,
        queue_length: 0,
        upload_speed: 0,
    }
}

#[test]
fn format_and_bitrate_tiers_cover_every_bucket() {
    let cases: Vec<(&str, Option<&str>, Option<u32>, u8)> = vec![
        ("track.flac", Some("flac"), None, 50),
        ("track.wav", None, None, 50),
        ("track (ALAC).m4a", None, Some(256), 50),
        ("track.ape", Some("APE"), Some(192), 50),
        ("track.wv", None, None, 50),
        ("track.mp3", Some("mp3"), Some(320), 42),
        ("track.mp3", Some("mp3"), Some(500), 42),
        ("track.mp3", Some("mp3"), Some(256), 36),
        ("track.mp3", Some("mp3"), Some(300), 36),
        ("track (V0).mp3", Some("mp3"), None, 36),
        ("track V0.mp3", Some("mp3"), Some(0), 36),
        ("track.mp3", Some("mp3"), Some(192), 24),
        ("track.mp3", Some("mp3"), Some(191), 10),
        ("track.mp3", Some("mp3"), Some(128), 10),
        ("track.mp3", Some("mp3"), Some(1), 10),
        ("track.mp3", Some("mp3"), None, 15),
        ("track.mp3", None, Some(0), 15),
    ];
    for (path, format, bitrate, expected) in cases {
        let score = compute_quality_score(&signals(path, format, bitrate));
        assert_eq!(
            score.format_bitrate, expected,
            "path {path} format {format:?} bitrate {bitrate:?}"
        );
    }
}

#[test]
fn lossless_and_v0_detection_from_format_extension_and_codec_tokens() {
    for format in LOSSLESS_FORMATS {
        assert!(is_lossless(Some(format), "track.bin"), "format {format}");
    }
    for token in ["(V0)", "V0", "track (v0).mp3", "track-v0", "V0 - track.mp3"] {
        assert!(has_v0_marker(token), "marker {token}");
    }
    for token in ["video.mp3", "track v20.mp3", "version0.mp3", "track.mp3"] {
        assert!(!has_v0_marker(token), "marker {token}");
    }
    assert!(is_lossless(Some(".FLAC"), "track"));
    assert!(is_lossless(None, "Album\\track.aiff"));
    assert!(is_lossless(None, "Album/track (alac).m4a"));
    assert!(!is_lossless(Some("mp3"), "Album/track.mp3"));
    assert!(!is_lossless(None, "Album/shape.mp3"));
}

#[test]
fn consistency_scores_plausible_inconsistent_and_missing_data() {
    let mut lossy = QualitySignals {
        path: "track.mp3",
        format: Some("mp3"),
        bitrate: Some(320),
        size: 9_600_000,
        duration: Some(240),
        ..QualitySignals::default()
    };
    let plausible = compute_quality_score(&lossy);
    assert_eq!(plausible.consistency, 15);
    assert!(!plausible.inconsistent);
    assert!(plausible.warning.is_none());

    lossy.size = 10_560_000;
    let upper_edge = compute_quality_score(&lossy);
    assert_eq!(upper_edge.consistency, 15);

    lossy.size = 8_640_000;
    let lower_edge = compute_quality_score(&lossy);
    assert_eq!(lower_edge.consistency, 15);

    lossy.size = 10_800_000;
    let inconsistent = compute_quality_score(&lossy);
    assert_eq!(inconsistent.consistency, 0);
    assert!(inconsistent.inconsistent);
    assert!(
        inconsistent
            .warning
            .as_deref()
            .is_some_and(|text| text.contains("bitrate"))
    );

    for (size, duration, bitrate) in [
        (1000, None, Some(320)),
        (0, Some(240), Some(320)),
        (9_600_000, Some(240), None),
        (9_600_000, Some(0), Some(320)),
        (9_600_000, Some(240), Some(0)),
    ] {
        let missing = compute_quality_score(&QualitySignals {
            path: "track.mp3",
            format: Some("mp3"),
            bitrate,
            size,
            duration,
            ..QualitySignals::default()
        });
        assert_eq!(missing.consistency, 7, "size {size} duration {duration:?}");
        assert!(!missing.inconsistent);
        assert!(missing.warning.is_none());
    }
}

#[test]
fn lossless_consistency_uses_plausible_range_without_advertised_bitrate() {
    let plausible = compute_quality_score(&QualitySignals {
        path: "track.flac",
        format: Some("flac"),
        bitrate: None,
        size: 25_000_000,
        duration: Some(200),
        ..QualitySignals::default()
    });
    assert_eq!(plausible.consistency, 15);
    assert!(!plausible.inconsistent);

    let wav = compute_quality_score(&QualitySignals {
        path: "track.wav",
        format: Some("wav"),
        bitrate: Some(1000),
        size: 1_411_200,
        duration: Some(8),
        ..QualitySignals::default()
    });
    assert_eq!(wav.consistency, 15);

    let implausible = compute_quality_score(&QualitySignals {
        path: "track.flac",
        format: Some("flac"),
        bitrate: None,
        size: 1_000,
        duration: Some(200),
        ..QualitySignals::default()
    });
    assert_eq!(implausible.consistency, 0);
    assert!(implausible.inconsistent);
    assert!(implausible.warning.is_some());

    let missing_duration = compute_quality_score(&QualitySignals {
        path: "track.flac",
        format: Some("flac"),
        size: 25_000_000,
        duration: None,
        ..QualitySignals::default()
    });
    assert_eq!(missing_duration.consistency, 7);
}

#[test]
fn availability_components_scale_and_cap() {
    let queue_cases = [(0, 10), (1, 9), (4, 6), (9, 1), (10, 0), (25, 0)];
    for (queue, expected) in queue_cases {
        let score = compute_quality_score(&QualitySignals {
            queue_length: queue,
            ..QualitySignals::default()
        });
        assert_eq!(score.queue, expected, "queue {queue}");
    }
    let reference = QUALITY_UPLOAD_SPEED_REFERENCE;
    let speed_cases = [
        (0, 0),
        (reference / 4, 2),
        (reference / 2, 5),
        (reference, 10),
        (reference * 2, 10),
    ];
    for (speed, expected) in speed_cases {
        let score = compute_quality_score(&QualitySignals {
            upload_speed: speed,
            ..QualitySignals::default()
        });
        assert_eq!(score.upload_speed, expected, "speed {speed}");
    }
    let combinations = [
        (true, 0, reference, 35),
        (true, 4, reference / 2, 26),
        (true, QUALITY_MAX_QUEUE, 0, 15),
        (false, 2, reference / 4, 10),
        (false, QUALITY_MAX_QUEUE, reference * 3, 10),
        (false, QUALITY_MAX_QUEUE, 0, 0),
    ];
    for (free_slot, queue_length, upload_speed, expected) in combinations {
        let score = compute_quality_score(&QualitySignals {
            free_slot,
            queue_length,
            upload_speed,
            ..QualitySignals::default()
        });
        assert_eq!(
            score.availability, expected,
            "slot {free_slot} queue {queue_length} speed {upload_speed}"
        );
        assert_eq!(
            score.availability,
            score.free_slot + score.queue + score.upload_speed
        );
    }
}

#[test]
fn totals_caps_tooltip_and_components_are_consistent() {
    let max = compute_quality_score(&QualitySignals {
        path: "track.flac",
        format: Some("flac"),
        bitrate: None,
        size: 25_000_000,
        duration: Some(200),
        free_slot: true,
        queue_length: 0,
        upload_speed: QUALITY_UPLOAD_SPEED_REFERENCE * 4,
    });
    assert_eq!(max.format_bitrate, 50);
    assert_eq!(max.consistency, 15);
    assert_eq!(max.availability, 35);
    assert_eq!(max.total, 100);
    assert_eq!(max.disclaimer(), QUALITY_DISCLAIMER);
    let tooltip = max.tooltip();
    assert!(tooltip.contains(QUALITY_DISCLAIMER));
    assert!(tooltip.contains("50/50"));
    assert!(tooltip.contains("15/15"));
    assert!(tooltip.contains("35/35"));

    let low = compute_quality_score(&QualitySignals {
        path: "track.mp3",
        format: Some("mp3"),
        bitrate: None,
        size: 0,
        duration: None,
        free_slot: false,
        queue_length: QUALITY_MAX_QUEUE + 5,
        upload_speed: 0,
    });
    assert_eq!(low.format_bitrate, 15);
    assert_eq!(low.consistency, 7);
    assert_eq!(low.availability, 0);
    assert_eq!(low.total, 22);
    assert!(low.total <= 100);

    let inconsistent = compute_quality_score(&QualitySignals {
        path: "track.mp3",
        format: Some("mp3"),
        bitrate: Some(320),
        size: 1_000,
        duration: Some(200),
        free_slot: true,
        queue_length: 0,
        upload_speed: QUALITY_UPLOAD_SPEED_REFERENCE,
    });
    assert_eq!(inconsistent.total, 42 + 35);
    assert!(inconsistent.tooltip().contains("Warning:"));
    assert!(inconsistent.tooltip().contains(QUALITY_DISCLAIMER));
}
