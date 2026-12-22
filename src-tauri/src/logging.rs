use std::collections::VecDeque;
use std::io::{self, Write};
use std::sync::{Arc, Mutex, Once, OnceLock};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::prelude::*;

const MAX_LOG_LINES: usize = 1000;
const REDACTED: &str = "[redacted]";
const REDACTED_PATH: &str = "[redacted-path]";

#[derive(Clone, Default)]
pub struct LogBuffer {
    lines: Arc<Mutex<VecDeque<String>>>,
}

impl LogBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_line(&self, line: impl Into<String>) {
        let mut guard = match self.lines.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.push_back(line.into());
        while guard.len() > MAX_LOG_LINES {
            guard.pop_front();
        }
    }

    pub fn lines(&self) -> Vec<String> {
        let guard = match self.lines.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        guard.iter().cloned().collect()
    }

    pub fn text(&self) -> String {
        self.lines().join("\n")
    }
}

struct LogWriter {
    buffer: LogBuffer,
    pending: Vec<u8>,
    stderr: io::Stderr,
}

impl LogWriter {
    fn new(buffer: LogBuffer) -> Self {
        Self {
            buffer,
            pending: Vec::new(),
            stderr: io::stderr(),
        }
    }

    fn capture_lines(&mut self) {
        while let Some(position) = self.pending.iter().position(|byte| *byte == b'\n') {
            let mut line: Vec<u8> = self.pending.drain(..=position).collect();
            line.pop();
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            let text = String::from_utf8_lossy(&line).into_owned();
            if !text.is_empty() {
                self.buffer.push_line(text);
            }
        }
    }

    fn capture_pending(&mut self) {
        if self.pending.is_empty() {
            return;
        }
        let text = String::from_utf8_lossy(&self.pending).into_owned();
        self.pending.clear();
        let trimmed = text.trim_end_matches('\r');
        if !trimmed.is_empty() {
            self.buffer.push_line(trimmed.to_owned());
        }
    }
}

impl Write for LogWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let _ = self.stderr.write_all(buf);
        self.pending.extend_from_slice(buf);
        self.capture_lines();
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.capture_pending();
        let _ = self.stderr.flush();
        Ok(())
    }
}

impl Drop for LogWriter {
    fn drop(&mut self) {
        self.capture_pending();
    }
}

struct LogMakeWriter {
    buffer: LogBuffer,
}

impl<'a> MakeWriter<'a> for LogMakeWriter {
    type Writer = LogWriter;

    fn make_writer(&'a self) -> Self::Writer {
        LogWriter::new(self.buffer.clone())
    }
}

static LOG_BUFFER: OnceLock<LogBuffer> = OnceLock::new();
static LOG_INIT: Once = Once::new();

pub fn init() -> LogBuffer {
    let buffer = LOG_BUFFER.get_or_init(LogBuffer::new).clone();
    LOG_INIT.call_once(|| {
        let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
        let layer = tracing_subscriber::fmt::layer()
            .with_ansi(false)
            .with_writer(LogMakeWriter {
                buffer: buffer.clone(),
            });
        let _ = tracing_subscriber::registry()
            .with(filter)
            .with(layer)
            .try_init();
    });
    buffer
}

pub fn sanitize_logs(text: &str, sensitive: &[String]) -> String {
    let mut output = redact_secrets(text);
    output = redact_paths(&output);
    for value in sensitive {
        let trimmed = value.trim();
        if trimmed.is_empty() || trimmed == REDACTED || trimmed == REDACTED_PATH {
            continue;
        }
        output = replace_ci(&output, trimmed, REDACTED);
    }
    output
}

fn char_len(byte: u8) -> usize {
    match byte {
        0x00..=0x7F => 1,
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF7 => 4,
        _ => 1,
    }
}

fn starts_with_ci(bytes: &[u8], index: usize, needle: &[u8]) -> bool {
    index + needle.len() <= bytes.len()
        && bytes[index..index + needle.len()].eq_ignore_ascii_case(needle)
}

fn secret_keyword_len(bytes: &[u8], index: usize) -> Option<usize> {
    if index > 0 && bytes[index - 1].is_ascii_alphabetic() {
        return None;
    }
    for keyword in [
        b"password".as_slice(),
        b"token".as_slice(),
        b"secret".as_slice(),
    ] {
        if starts_with_ci(bytes, index, keyword) {
            let after = index + keyword.len();
            if after < bytes.len() && bytes[after].is_ascii_alphanumeric() {
                continue;
            }
            return Some(keyword.len());
        }
    }
    None
}

fn secret_value_bounds(text: &str, index: usize) -> Option<(usize, usize)> {
    let bytes = text.as_bytes();
    let keyword_len = secret_keyword_len(bytes, index)?;
    let mut cursor = index + keyword_len;
    while cursor < bytes.len() && matches!(bytes[cursor], b' ' | b'\t') {
        cursor += 1;
    }
    if cursor < bytes.len() && matches!(bytes[cursor], b'"' | b'\'') {
        let mut next = cursor + 1;
        while next < bytes.len() && matches!(bytes[next], b' ' | b'\t') {
            next += 1;
        }
        if next < bytes.len() && matches!(bytes[next], b'=' | b':') {
            cursor = next;
        }
    }
    if cursor >= bytes.len() || !matches!(bytes[cursor], b'=' | b':') {
        return None;
    }
    cursor += 1;
    while cursor < bytes.len() && matches!(bytes[cursor], b' ' | b'\t') {
        cursor += 1;
    }
    if cursor >= bytes.len() || matches!(bytes[cursor], b'\n' | b'\r') {
        return None;
    }
    let value_start = cursor;
    let value_end = if matches!(bytes[cursor], b'"' | b'\'') {
        let quote = bytes[cursor];
        let mut end = cursor + 1;
        while end < bytes.len() {
            let byte = bytes[end];
            if byte == b'\n' || byte == b'\r' {
                break;
            }
            if byte == b'\\' && end + 1 < bytes.len() {
                end += 2;
                continue;
            }
            if byte == quote {
                end += 1;
                break;
            }
            end += char_len(byte);
        }
        end
    } else {
        let mut end = cursor;
        while end < bytes.len() {
            let byte = bytes[end];
            if byte.is_ascii_whitespace()
                || matches!(
                    byte,
                    b',' | b';' | b'&' | b')' | b']' | b'}' | b'<' | b'>' | b'"' | b'\''
                )
            {
                break;
            }
            end += char_len(byte);
        }
        end
    };
    (value_end > value_start).then_some((value_start, value_end))
}

fn redact_secrets(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut output = String::with_capacity(text.len());
    let (mut copied, mut index) = (0, 0);
    while index < bytes.len() {
        if let Some((start, end)) = secret_value_bounds(text, index) {
            output.push_str(&text[copied..start]);
            output.push_str(REDACTED);
            copied = end;
            index = end;
        } else {
            index += char_len(bytes[index]);
        }
    }
    output.push_str(&text[copied..]);
    output
}

fn path_token_end(text: &str, index: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let previous = index.checked_sub(1).and_then(|at| bytes.get(at).copied());
    let file_url = starts_with_ci(bytes, index, b"file://")
        && previous.is_none_or(|byte| !byte.is_ascii_alphanumeric());
    let windows_drive = index + 2 < bytes.len()
        && bytes[index].is_ascii_alphabetic()
        && bytes[index + 1] == b':'
        && matches!(bytes[index + 2], b'\\' | b'/')
        && previous.is_none_or(|byte| !(byte.is_ascii_alphanumeric() || byte == b'_'));
    let unc = index + 2 < bytes.len()
        && bytes[index] == b'\\'
        && bytes[index + 1] == b'\\'
        && !matches!(
            bytes[index + 2],
            b' ' | b'\t' | b'\n' | b'\r' | b'"' | b'\''
        )
        && previous
            .is_none_or(|byte| !(byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'\\'));
    let unix = bytes[index] == b'/'
        && index + 1 < bytes.len()
        && !matches!(
            bytes[index + 1],
            b'/' | b' '
                | b'\t'
                | b'\n'
                | b'\r'
                | b'"'
                | b'\''
                | b')'
                | b']'
                | b'}'
                | b'<'
                | b'>'
                | b'|'
                | b','
                | b';'
        )
        && previous.is_none_or(|byte| {
            !(byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'/' | b':' | b'\\'))
        });
    if !(file_url || windows_drive || unc || unix) {
        return None;
    }
    let quote = previous.filter(|byte| matches!(byte, b'"' | b'\''));
    let mut end = index;
    while end < bytes.len() {
        let byte = bytes[end];
        if let Some(quote) = quote {
            if byte == b'\n' || byte == b'\r' || byte == quote {
                break;
            }
        } else if byte.is_ascii_whitespace()
            || matches!(
                byte,
                b'"' | b'\'' | b'`' | b')' | b']' | b'}' | b'<' | b'>' | b'|' | b',' | b';'
            )
        {
            break;
        }
        end += char_len(byte);
    }
    (end > index).then_some(end)
}

fn redact_paths(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut output = String::with_capacity(text.len());
    let (mut copied, mut index) = (0, 0);
    while index < bytes.len() {
        if let Some(end) = path_token_end(text, index) {
            output.push_str(&text[copied..index]);
            output.push_str(REDACTED_PATH);
            copied = end;
            index = end;
        } else {
            index += char_len(bytes[index]);
        }
    }
    output.push_str(&text[copied..]);
    output
}

fn replace_ci(text: &str, needle: &str, replacement: &str) -> String {
    let needle_bytes = needle.as_bytes();
    if needle_bytes.is_empty() {
        return text.to_owned();
    }
    let bytes = text.as_bytes();
    let mut output = String::with_capacity(text.len());
    let (mut copied, mut index) = (0, 0);
    while index + needle_bytes.len() <= bytes.len() {
        if bytes[index..index + needle_bytes.len()].eq_ignore_ascii_case(needle_bytes) {
            output.push_str(&text[copied..index]);
            output.push_str(replacement);
            index += needle_bytes.len();
            copied = index;
        } else {
            index += char_len(bytes[index]);
        }
    }
    output.push_str(&text[copied..]);
    output
}

#[cfg(test)]
mod tests;
