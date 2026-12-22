use crate::analysis::DetectedKey;

const MAJOR_NAMES: [&str; 12] = [
    "C", "Db", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
];
const MINOR_NAMES: [&str; 12] = [
    "C", "C#", "D", "Eb", "E", "F", "F#", "G", "G#", "A", "Bb", "B",
];
const MAJOR_CAMELOT: [u8; 12] = [8, 3, 10, 5, 12, 7, 2, 9, 4, 11, 6, 1];
const MINOR_CAMELOT: [u8; 12] = [5, 12, 7, 2, 9, 4, 11, 6, 1, 8, 3, 10];
const CAMELOT_MAJOR_PC: [usize; 12] = [11, 6, 1, 8, 3, 10, 5, 0, 7, 2, 9, 4];
const CAMELOT_MINOR_PC: [usize; 12] = [8, 3, 10, 5, 0, 7, 2, 9, 4, 11, 6, 1];

pub(crate) fn detected_key(pc: usize, major: bool) -> DetectedKey {
    DetectedKey {
        musical: musical_name(pc, major),
        camelot: camelot_string(pc, major),
    }
}

fn musical_name(pc: usize, major: bool) -> String {
    let pc = pc % 12;
    let name = if major {
        MAJOR_NAMES[pc]
    } else {
        MINOR_NAMES[pc]
    };
    let mode = if major { "major" } else { "minor" };
    format!("{name} {mode}")
}

fn camelot_string(pc: usize, major: bool) -> String {
    let pc = pc % 12;
    let number = if major {
        MAJOR_CAMELOT[pc]
    } else {
        MINOR_CAMELOT[pc]
    };
    let letter = if major { 'B' } else { 'A' };
    format!("{number}{letter}")
}

pub fn normalize_musical_key(input: &str) -> Option<String> {
    let (pc, major) = parse_key(input)?;
    Some(musical_name(pc, major))
}

pub fn camelot_notation(musical_key: &str) -> Option<String> {
    let (pc, major) = parse_key(musical_key)?;
    Some(camelot_string(pc, major))
}

fn parse_key(input: &str) -> Option<(usize, bool)> {
    parse_camelot(input).or_else(|| parse_musical(input))
}

fn parse_camelot(input: &str) -> Option<(usize, bool)> {
    let trimmed = input.trim();
    let mut chars = trimmed.chars();
    let last = chars.next_back()?;
    let head = chars.as_str();
    if head.is_empty() || !head.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let number: u8 = head.parse().ok()?;
    if !(1..=12).contains(&number) {
        return None;
    }
    let idx = (number - 1) as usize;
    match last.to_ascii_uppercase() {
        'A' => Some((CAMELOT_MINOR_PC[idx], false)),
        'B' => Some((CAMELOT_MAJOR_PC[idx], true)),
        _ => None,
    }
}

fn parse_musical(input: &str) -> Option<(usize, bool)> {
    let normalized: String = input
        .trim()
        .to_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-' && *c != '_')
        .map(|c| match c {
            '♯' => '#',
            '♭' => 'b',
            other => other,
        })
        .collect();
    let mut chars = normalized.chars();
    let letter = chars.next()?;
    let base = match letter {
        'c' => 0usize,
        'd' => 2,
        'e' => 4,
        'f' => 5,
        'g' => 7,
        'a' => 9,
        'b' => 11,
        _ => return None,
    };
    let rest = chars.as_str();
    let (accidental, suffix) = if let Some(rest) = rest.strip_prefix('#') {
        (1i8, rest)
    } else if let Some(rest) = rest.strip_prefix('b') {
        (-1i8, rest)
    } else {
        (0i8, rest)
    };
    let pc = (base as i8 + accidental).rem_euclid(12) as usize;
    match suffix {
        "" | "maj" | "major" => Some((pc, true)),
        "m" | "min" | "minor" | "moll" => Some((pc, false)),
        _ => None,
    }
}
