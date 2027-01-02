const SOURCE_EXCERPT_LIMIT: usize = 80;
const SOURCE_EXCERPT_PREFIX: usize = 44;
const SOURCE_EXCERPT_SUFFIX: usize = 16;

pub fn should_escape(character: char) -> bool {
    character.is_control()
        || matches!(
            character,
            '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
        )
}

pub fn escape_control_chars(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        if should_escape(character) {
            escaped.extend(character.escape_default());
        } else {
            escaped.push(character);
        }
    }
    escaped
}

/// Formats a source expression for diagnostic messages as a concise single line.
///
/// Short single-line expressions are kept verbatim. Long expressions are cut at
/// character boundaries with a deterministic content hash so distinct expressions
/// sharing the same prefix and suffix remain distinguishable.
pub fn source_excerpt(raw: &str) -> String {
    let needs_normalize = raw
        .chars()
        .any(|c| matches!(c, '\n' | '\r' | '\t') || should_escape(c));
    let single_line = if needs_normalize {
        normalize_excerpt_whitespace(raw)
    } else {
        raw.to_owned()
    };
    let count = single_line.chars().count();
    if count <= SOURCE_EXCERPT_LIMIT {
        return single_line;
    }
    let mut head_end = single_line.len();
    let mut tail_start = 0;
    let tail_index = count - SOURCE_EXCERPT_SUFFIX;
    for (index, (byte_offset, _)) in single_line.char_indices().enumerate() {
        if index == SOURCE_EXCERPT_PREFIX {
            head_end = byte_offset;
        }
        if index == tail_index {
            tail_start = byte_offset;
            break;
        }
    }
    let head = single_line[..head_end].trim_end();
    let tail = single_line[tail_start..].trim_start();
    let hash = fnv1a_32(raw.as_bytes());
    format!("{head}…{tail} [#{hash:08x}]")
}

fn normalize_excerpt_whitespace(raw: &str) -> String {
    let mut normalized = String::with_capacity(raw.len());
    let mut pending_space = false;
    for character in raw.chars() {
        if character.is_whitespace() {
            pending_space = !normalized.is_empty();
        } else {
            if pending_space {
                normalized.push(' ');
                pending_space = false;
            }
            if should_escape(character) {
                normalized.extend(character.escape_default());
            } else {
                normalized.push(character);
            }
        }
    }
    normalized
}

fn fnv1a_32(bytes: &[u8]) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for &byte in bytes {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}
