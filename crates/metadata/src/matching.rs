use crate::extensions::strip_audio_extension;
use crate::model::{MatchResult, TrackCandidate, TrackQuery};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

pub const MATCH_THRESHOLD: f32 = 0.72;
pub const DURATION_TOLERANCE_SECS: u32 = 3;

const MIX_KEYWORDS: &[&str] = &[
    "mix", "remix", "edit", "dub", "version", "bootleg", "rework", "mashup", "refix", "vip",
];
const FEAT_WORDS: &[&str] = &["feat", "ft", "featuring"];

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedFilename {
    pub artist: Option<String>,
    pub title: String,
    pub album: Option<String>,
    pub track_number: Option<u32>,
    pub mix: Option<String>,
    pub extension: Option<String>,
}

fn collapse_spaces(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn valid_extension(ext: &str) -> bool {
    (1..=5).contains(&ext.len()) && ext.chars().all(|c| c.is_ascii_alphanumeric())
}

fn strip_track_prefix(input: &str) -> Option<(u32, &str)> {
    let trimmed = input.trim_start();
    let end = trimmed
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(trimmed.len());
    if end == 0 || end > 3 {
        return None;
    }
    let digits = &trimmed[..end];
    let rest = &trimmed[end..];
    let after_ws = rest.trim_start();
    let had_ws = after_ws.len() != rest.len();
    let sep = after_ws
        .chars()
        .next()
        .is_some_and(|c| matches!(c, '.' | ')' | ']' | '-' | '_'));
    let zero_space = had_ws && digits.len() >= 2 && digits.starts_with('0');
    if !sep && !zero_space {
        return None;
    }
    let remainder = after_ws.trim_start_matches(['.', ')', ']', '-', '_', ' ']);
    let remainder = remainder.trim();
    if remainder.is_empty() {
        return None;
    }
    Some((digits.parse().ok()?, remainder))
}

fn split_dash_chunks(input: &str) -> Vec<String> {
    let chars: Vec<char> = input.chars().collect();
    let mut chunks = Vec::new();
    let mut current = String::new();
    for (idx, &c) in chars.iter().enumerate() {
        if matches!(c, '-' | '\u{2013}' | '\u{2014}') {
            let hard = c == '\u{2013}' || c == '\u{2014}';
            let prev_ws = idx == 0 || chars[idx - 1].is_whitespace();
            let next_ws = idx + 1 == chars.len() || chars[idx + 1].is_whitespace();
            if hard || prev_ws || next_ws {
                let trimmed = current.trim();
                if !trimmed.is_empty() {
                    chunks.push(trimmed.to_string());
                }
                current.clear();
                continue;
            }
        }
        current.push(c);
    }
    let trimmed = current.trim();
    if !trimmed.is_empty() {
        chunks.push(trimmed.to_string());
    }
    chunks
}

fn is_track_chunk(chunk: &str) -> bool {
    (1..=3).contains(&chunk.len()) && chunk.chars().all(|c| c.is_ascii_digit())
}

fn has_mix_keyword(text: &str) -> bool {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .any(|word| MIX_KEYWORDS.contains(&word.to_ascii_lowercase().as_str()))
}

fn extract_mix(title: &str) -> Option<String> {
    let chars: Vec<char> = title.chars().collect();
    let mut found = None;
    let mut idx = 0;
    while idx < chars.len() {
        let close = match chars[idx] {
            '(' => ')',
            '[' => ']',
            _ => {
                idx += 1;
                continue;
            }
        };
        if let Some(rel) = chars[idx + 1..].iter().position(|&c| c == close) {
            let end = idx + 1 + rel;
            let inner: String = chars[idx + 1..end].iter().collect();
            if has_mix_keyword(&inner) {
                found = Some(inner.trim().to_string());
            }
            idx = end + 1;
        } else {
            idx += 1;
        }
    }
    if found.is_some() {
        return found;
    }
    let chunks = split_dash_chunks(title);
    if chunks.len() > 1
        && let Some(last) = chunks.last()
        && has_mix_keyword(last)
    {
        return Some(last.clone());
    }
    None
}

pub fn parse_filename(input: &str) -> ParsedFilename {
    let unified = input.replace('\\', "/");
    let trimmed = unified.trim();
    let (dir_part, file_part) = match trimmed.rfind('/') {
        Some(idx) => (&trimmed[..idx], &trimmed[idx + 1..]),
        None => ("", trimmed),
    };
    let (stem, extension) = match file_part.rfind('.') {
        Some(dot) if dot > 0 && valid_extension(&file_part[dot + 1..]) => (
            &file_part[..dot],
            Some(file_part[dot + 1..].to_ascii_lowercase()),
        ),
        _ => (file_part, None),
    };
    let album = dir_part
        .rsplit('/')
        .next()
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != ".")
        .map(ToOwned::to_owned);
    let cleaned = collapse_spaces(&stem.replace('_', " "));
    let mut track_number = None;
    let mut work = cleaned.clone();
    if let Some((number, remainder)) = strip_track_prefix(&cleaned) {
        track_number = Some(number);
        work = remainder.to_string();
    }
    let chunks = split_dash_chunks(&work);
    let (artist, title) = match chunks.len() {
        0 => (None, work.clone()),
        1 => (None, chunks[0].clone()),
        2 => (Some(chunks[0].clone()), chunks[1].clone()),
        _ => {
            if is_track_chunk(&chunks[1]) {
                if let Ok(number) = chunks[1].parse::<u32>() {
                    track_number = Some(number);
                }
                (Some(chunks[0].clone()), chunks[2..].join(" - "))
            } else {
                (Some(chunks[0].clone()), chunks[1..].join(" - "))
            }
        }
    };
    let title = collapse_spaces(&title);
    let artist = artist
        .map(|value| collapse_spaces(&value))
        .filter(|value| !value.is_empty());
    let mix = extract_mix(&title);
    ParsedFilename {
        artist,
        title,
        album,
        track_number,
        mix,
        extension,
    }
}

fn contains_feat_word(text: &str) -> bool {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .any(|word| FEAT_WORDS.contains(&word.to_ascii_lowercase().as_str()))
}

fn find_feat_clause_end(text: &str) -> usize {
    let bytes = text.as_bytes();
    for (idx, &byte) in bytes.iter().enumerate() {
        let c = byte as char;
        if matches!(c, '(' | '[' | '-' | '\u{2013}' | '\u{2014}') {
            return idx;
        }
    }
    text.len()
}

fn find_feat_marker(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut best: Option<usize> = None;
    for word in FEAT_WORDS {
        let mut from = 0;
        while let Some(rel) = text[from..].find(word) {
            let start = from + rel;
            let end = start + word.len();
            let prev_ok = start == 0 || !bytes[start - 1].is_ascii_alphanumeric();
            let next_ok = end == bytes.len() || !bytes[end].is_ascii_alphanumeric();
            if prev_ok && next_ok {
                best = Some(best.map_or(start, |current| current.min(start)));
                break;
            }
            from = start + word.len();
        }
    }
    best
}

fn strip_feat_clauses(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut kept = String::with_capacity(input.len());
    let mut idx = 0;
    while idx < chars.len() {
        let c = chars[idx];
        if c == '(' || c == '[' {
            let close = if c == '(' { ')' } else { ']' };
            if let Some(rel) = chars[idx + 1..].iter().position(|&ch| ch == close) {
                let end = idx + 1 + rel;
                let inner: String = chars[idx + 1..end].iter().collect();
                if contains_feat_word(&inner) {
                    idx = end + 1;
                    continue;
                }
            }
        }
        kept.push(c);
        idx += 1;
    }
    let lower = kept.to_ascii_lowercase();
    if let Some(start) = find_feat_marker(&lower) {
        let end = find_feat_clause_end(&kept[start..]);
        let mut result = String::with_capacity(kept.len());
        result.push_str(&kept[..start]);
        result.push_str(&kept[start + end..]);
        return result;
    }
    kept
}

pub fn normalize_text(input: &str) -> String {
    let input = strip_audio_extension(input);
    let folded: String = input
        .nfkd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .collect();
    let without_feat = strip_feat_clauses(&folded);
    let trimmed = without_feat.trim();
    let stripped = match strip_track_prefix(trimmed) {
        Some((_, remainder)) => remainder,
        None => trimmed,
    };
    let replaced = stripped.replace('&', " and ");
    let mut tokens = Vec::new();
    let mut current = String::new();
    for c in replaced.chars() {
        if c == '\'' || c == '\u{2019}' {
            continue;
        }
        if c.is_alphanumeric() {
            current.push(c);
        } else if !current.is_empty() {
            tokens.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens.join(" ")
}
pub fn normalize_artist(input: &str) -> String {
    normalize_text(input)
}
pub fn normalize_title(input: &str) -> String {
    normalize_text(input)
}
fn levenshtein(a: &[char], b: &[char]) -> usize {
    if a.is_empty() {
        return b.len();
    }
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current = vec![0usize; b.len() + 1];
    for (i, &ca) in a.iter().enumerate() {
        current[0] = i + 1;
        for (j, &cb) in b.iter().enumerate() {
            let cost = usize::from(ca != cb);
            current[j + 1] = (previous[j + 1] + 1)
                .min(current[j] + 1)
                .min(previous[j] + cost);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[b.len()]
}

fn normalized_similarity(a: &str, b: &str) -> f32 {
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if a == b {
        return 1.0;
    }
    let ac: Vec<char> = a.chars().collect();
    let bc: Vec<char> = b.chars().collect();
    let max_len = ac.len().max(bc.len());
    let edit_sim = 1.0 - (levenshtein(&ac, &bc) as f32 / max_len as f32);
    let at: HashSet<&str> = a.split_whitespace().collect();
    let bt: HashSet<&str> = b.split_whitespace().collect();
    let shared = at.intersection(&bt).count() as f32;
    let dice = (2.0 * shared) / (at.len() + bt.len()) as f32;
    (0.6 * edit_sim + 0.4 * dice).clamp(0.0, 1.0)
}

pub fn similarity(a: &str, b: &str) -> f32 {
    let na = normalize_text(a);
    let nb = normalize_text(b);
    normalized_similarity(&na, &nb)
}

fn score_candidate(query: &TrackQuery, candidate: &TrackCandidate) -> f32 {
    let title_query = normalize_title(&query.title);
    let title_candidate = normalize_title(&candidate.title);
    let title_sim = normalized_similarity(&title_query, &title_candidate);
    let artist_query = query
        .artist
        .as_deref()
        .map(normalize_artist)
        .unwrap_or_default();
    if artist_query.is_empty() {
        return title_sim;
    }
    let artist_candidate = normalize_artist(&candidate.artist);
    let artist_sim = normalized_similarity(&artist_query, &artist_candidate);
    (0.65 * title_sim + 0.35 * artist_sim).clamp(0.0, 1.0)
}

pub fn match_track(query: &TrackQuery, candidates: &[TrackCandidate]) -> Option<MatchResult> {
    let query_isrc = query
        .isrc
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if let Some(isrc) = query_isrc
        && let Some(candidate) = candidates.iter().find(|candidate| {
            candidate
                .isrc
                .as_deref()
                .is_some_and(|value| value.trim().eq_ignore_ascii_case(isrc))
        })
    {
        return Some(MatchResult {
            candidate: candidate.clone(),
            score: 1.0,
            matched_by_isrc: true,
        });
    }
    let mut best: Option<MatchResult> = None;
    for candidate in candidates {
        if let (Some(qd), Some(cd)) = (query.duration_secs, candidate.duration_secs)
            && qd.abs_diff(cd) > DURATION_TOLERANCE_SECS
        {
            continue;
        }
        let score = score_candidate(query, candidate);
        if score >= MATCH_THRESHOLD && best.as_ref().is_none_or(|current| score > current.score) {
            best = Some(MatchResult {
                candidate: candidate.clone(),
                score,
                matched_by_isrc: false,
            });
        }
    }
    best
}
