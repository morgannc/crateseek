//! Metadata provider implementations.

mod coverart;
mod deezer;
mod feeds;
mod itunes;
mod musicbrainz;

pub use coverart::CoverArtProvider;
pub use coverart::DEFAULT_BASE_URL as COVERART_BASE_URL;
pub use deezer::DEFAULT_BASE_URL as DEEZER_BASE_URL;
pub use deezer::DeezerProvider;
pub use feeds::DEFAULT_BASE_URL as FEEDS_BASE_URL;
pub use feeds::FeedsProvider;
pub use itunes::DEFAULT_BASE_URL as ITUNES_BASE_URL;
pub use itunes::ItunesProvider;
pub use musicbrainz::DEFAULT_BASE_URL as MUSICBRAINZ_BASE_URL;
pub use musicbrainz::MusicBrainzProvider;

use crate::matching::{normalize_artist, normalize_title};
use crate::model::TrackQuery;

pub(crate) const MAX_LIMIT: usize = 100;
pub(crate) const ARTIST_RELEASES_LIMIT: usize = 50;

pub(crate) fn encode_component(value: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 0x0F) as usize] as char);
        }
    }
    out
}

pub(crate) fn endpoint(base: &str, path: &str, params: &[(&str, &str)]) -> String {
    let mut url = format!("{}{}", base.trim_end_matches('/'), path);
    if params.is_empty() {
        return url;
    }
    url.push('?');
    for (index, (key, value)) in params.iter().enumerate() {
        if index > 0 {
            url.push('&');
        }
        url.push_str(&encode_component(key));
        url.push('=');
        url.push_str(&encode_component(value));
    }
    url
}

pub(crate) fn non_empty(value: Option<String>) -> Option<String> {
    value
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

pub(crate) fn track_search_term(query: &TrackQuery) -> String {
    let title = query.title.trim();
    match query
        .artist
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(artist) if !title.is_empty() => format!("{artist} {title}"),
        Some(artist) => artist.to_string(),
        None => title.to_string(),
    }
}

pub(crate) fn normalized_search_query(artist: &str, title: &str) -> String {
    let artist = normalize_artist(artist);
    let title = normalize_title(title);
    match (artist.is_empty(), title.is_empty()) {
        (false, false) => format!("{artist} {title}"),
        (false, true) => artist,
        (true, false) => title,
        (true, true) => String::new(),
    }
}

pub(crate) fn truncate_text(input: &str, max_chars: usize) -> String {
    if input.chars().count() <= max_chars {
        input.to_string()
    } else {
        input.chars().take(max_chars).collect()
    }
}

fn valid_ymd_prefix(input: &str) -> Option<&str> {
    let candidate = input.get(..10)?;
    let bytes = candidate.as_bytes();
    if bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let digits_ok = bytes
        .iter()
        .enumerate()
        .all(|(index, byte)| index == 4 || index == 7 || byte.is_ascii_digit());
    if !digits_ok {
        return None;
    }
    let year = candidate.get(0..4)?.parse::<u32>().ok()?;
    let month = candidate.get(5..7)?.parse::<u32>().ok()?;
    let day = candidate.get(8..10)?.parse::<u32>().ok()?;
    if year == 0 || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    Some(candidate)
}

fn month_number(token: &str) -> Option<u32> {
    const MONTHS: [&str; 12] = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];
    let token = token.trim_matches(',');
    MONTHS
        .iter()
        .position(|month| token.eq_ignore_ascii_case(month))
        .map(|index| index as u32 + 1)
}

fn parse_rfc2822_ymd(input: &str) -> Option<String> {
    let tokens: Vec<&str> = input.split_whitespace().collect();
    for (index, token) in tokens.iter().enumerate() {
        let Some(month) = month_number(token) else {
            continue;
        };
        if index == 0 || index + 1 >= tokens.len() {
            return None;
        }
        let Ok(day) = tokens[index - 1].trim_matches(',').parse::<u32>() else {
            return None;
        };
        let Ok(year) = tokens[index + 1].trim_matches(',').parse::<u32>() else {
            return None;
        };
        if year == 0 || year > 9999 || !(1..=31).contains(&day) {
            return None;
        }
        return Some(format!("{year:04}-{month:02}-{day:02}"));
    }
    None
}

pub(crate) fn date_ymd(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if let Some(prefix) = valid_ymd_prefix(trimmed) {
        return Some(prefix.to_string());
    }
    parse_rfc2822_ymd(trimmed)
}

pub(crate) fn normalize_date(input: &str) -> Option<String> {
    date_ymd(input)
}

pub(crate) fn normalize_provider_date(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(date_ymd(trimmed).unwrap_or_else(|| trimmed.to_string()))
}
