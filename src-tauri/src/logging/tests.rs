use super::*;

#[test]
fn sanitizes_paths_usernames_and_secrets_but_keeps_messages() {
    let sensitive = vec![
        "alice".to_owned(),
        "/home/alice/Music".to_owned(),
        "/tmp/crateseek-data".to_owned(),
        "/tmp/crateseek-cache".to_owned(),
    ];
    let input = concat!(
        "2026-12-22 INFO peer connected user=alice\n",
        "2026-12-22 WARN opened /home/alice/Music/track.flac successfully\n",
        "2026-12-22 INFO path=\"C:\\\\Users\\\\alice\\\\file\" password=hunter2 token=abc123 secret: s3cr3t\n",
        "2026-12-22 INFO fetch file:///home/alice/Music/cover.jpg\n",
        "2026-12-22 INFO cache /tmp/crateseek-cache/index.db data /tmp/crateseek-data/app.db\n",
        "non-sensitive log content survives"
    );
    let output = sanitize_logs(input, &sensitive);
    for forbidden in [
        "alice",
        "/home/alice/Music",
        "C:\\Users\\alice\\file",
        "hunter2",
        "abc123",
        "s3cr3t",
        "crateseek-cache",
        "crateseek-data",
    ] {
        assert!(
            !output.contains(forbidden),
            "leaked {forbidden:?}: {output}"
        );
    }
    assert!(output.contains("peer connected"));
    assert!(output.contains("opened"));
    assert!(output.contains("non-sensitive log content survives"));
    assert!(output.contains("[redacted-path]"));
    assert!(output.contains("password=[redacted]"));
}

#[test]
fn sanitizes_quoted_and_embedded_paths() {
    let input = concat!(
        "source=\"/home/alice/My Music/song.flac\" and 'C:\\Users\\alice\\My Music\\a.mp3' ",
        "windows=C:\\Users\\alice\\file.txt relative=Music/track.flac url=https://example.com/a/b ",
        "\"file:///home/alice/My Music/song.flac\""
    );
    let output = sanitize_logs(input, &[]);
    assert!(!output.contains("alice"));
    assert!(!output.contains("My Music"));
    assert!(output.contains("relative=Music/track.flac"));
    assert!(output.contains("url=https://example.com/a/b"));
}

#[test]
fn redacts_json_style_secret_fields() {
    let input = r#"{"user":"alice","password":"hunter2","access_token":"zqx","secret":"shh"}"#;
    let output = sanitize_logs(input, &["alice".to_owned()]);
    assert!(!output.contains("alice"));
    assert!(!output.contains("hunter2"));
    assert!(!output.contains("zqx"));
    assert!(!output.contains("shh"));
    assert!(output.contains("\"password\":[redacted]"));
}

#[test]
fn bounded_buffer_evicts_oldest_lines() {
    let buffer = LogBuffer::new();
    for index in 0..MAX_LOG_LINES + 5 {
        buffer.push_line(format!("line-{index}"));
    }
    let lines = buffer.lines();
    let expected_last = format!("line-{}", MAX_LOG_LINES + 4);
    assert_eq!(lines.len(), MAX_LOG_LINES);
    assert_eq!(lines.first().map(String::as_str), Some("line-5"));
    assert_eq!(
        lines.last().map(String::as_str),
        Some(expected_last.as_str())
    );
}
