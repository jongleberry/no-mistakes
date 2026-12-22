//! Brace expansion for `import.meta.glob` patterns.
//!
//! Vite hands a pattern to picomatch, which expands `{a,b}` into one pattern
//! per alternative before it matches anything. Each alternative is then judged
//! alone: its own `/` split, its own leading dot. A pattern the analyzer cannot
//! expand exactly is an error, so the caller records an unknown import rather
//! than a guessed one.

/// Largest number of alternatives one pattern may expand into.
pub const MAX_BRACE_EXPANSIONS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BraceError {
    /// More than [`MAX_BRACE_EXPANSIONS`] alternatives.
    TooMany,
    /// A numeric or alphabetic range such as `{1..3}`.
    Range,
    /// A `{` without a `}`, or braces nested in a literal group.
    Unbalanced,
}

/// Expands every `{a,b}` group, outermost first, keeping `\` escapes, `[...]`
/// classes and comma-less groups such as `{a}` (literal braces in picomatch).
pub fn expand_braces(pattern: &str) -> Result<Vec<String>, BraceError> {
    let Some((start, end)) = first_group(pattern)? else {
        return Ok(vec![escape_stray_closers(pattern)]);
    };
    let inner = &pattern[start + 1..end];
    let alternatives = split_alternatives(inner);
    let prefix = escape_stray_closers(&pattern[..start]);
    let suffix = expand_braces(&pattern[end + 1..])?;
    if alternatives.len() == 1 {
        if is_range(inner) {
            return Err(BraceError::Range);
        }
        if first_group(inner)?.is_some() {
            return Err(BraceError::Unbalanced);
        }
        return Ok(suffix
            .iter()
            .map(|rest| format!("{prefix}\\{{{inner}\\}}{rest}"))
            .collect());
    }
    let mut expanded = Vec::new();
    for alternative in alternatives {
        expanded.extend(expand_braces(alternative)?);
        if expanded.len().saturating_mul(suffix.len()) > MAX_BRACE_EXPANSIONS {
            return Err(BraceError::TooMany);
        }
    }
    let mut all = Vec::with_capacity(expanded.len() * suffix.len());
    for alternative in &expanded {
        for rest in &suffix {
            all.push(format!("{prefix}{alternative}{rest}"));
        }
    }
    Ok(all)
}

/// Byte offsets of the first top-level `{` and its matching `}`.
fn first_group(pattern: &str) -> Result<Option<(usize, usize)>, BraceError> {
    let bytes = pattern.as_bytes();
    let mut index = 0;
    let mut open = None;
    let mut depth = 0usize;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => index += 1,
            b'[' => index = class_end(bytes, index),
            b'{' => {
                depth += 1;
                open.get_or_insert(index);
            }
            // A lone `}` is a literal character, as in picomatch.
            b'}' if depth == 0 => {}
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Ok(open.map(|start| (start, index)));
                }
            }
            _ => {}
        }
        index += 1;
    }
    if depth == 0 {
        Ok(None)
    } else {
        Err(BraceError::Unbalanced)
    }
}

/// Whether the pattern holds an extglob group (`?(`, `*(`, `+(`, `@(`, `!(`).
/// picomatch expands these, `globset` does not, and Vite's own result differs
/// by group, so the analyzer treats the pattern as unknown. A plain `(group)`
/// is not one.
pub fn has_extglob(pattern: &str) -> bool {
    let bytes = pattern.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => index += 1,
            b'[' => index = class_end(bytes, index),
            b'?' | b'*' | b'+' | b'@' | b'!' if bytes.get(index + 1) == Some(&b'(') => return true,
            _ => {}
        }
        index += 1;
    }
    false
}

/// Escapes each `}` outside a class: the glob matcher rejects a lone one.
fn escape_stray_closers(text: &str) -> String {
    let bytes = text.as_bytes();
    let (mut out, mut from, mut index) = (String::new(), 0, 0);
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => index += 1,
            b'[' => index = class_end(bytes, index),
            b'}' => {
                out.push_str(&text[from..index]);
                out.push_str("\\}");
                from = index + 1;
            }
            _ => {}
        }
        index += 1;
    }
    out.push_str(&text[from..]);
    out
}

/// Offset of the `]` closing the class opened at `start`, or `start` when none.
fn class_end(bytes: &[u8], start: usize) -> usize {
    let mut index = start + 1;
    if matches!(bytes.get(index), Some(b'!' | b'^')) {
        index += 1;
    }
    if bytes.get(index) == Some(&b']') {
        index += 1;
    }
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => index += 1,
            b']' => return index,
            _ => {}
        }
        index += 1;
    }
    start
}

fn split_alternatives(inner: &str) -> Vec<&str> {
    let bytes = inner.as_bytes();
    let (mut parts, mut depth, mut from, mut index) = (Vec::new(), 0usize, 0, 0);
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => index += 1,
            b'[' => index = class_end(bytes, index),
            b'{' => depth += 1,
            b'}' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                parts.push(&inner[from..index]);
                from = index + 1;
            }
            _ => {}
        }
        index += 1;
    }
    parts.push(&inner[from..]);
    parts
}

fn is_range(inner: &str) -> bool {
    inner
        .split_once("..")
        .is_some_and(|(from, to)| !from.is_empty() && !to.is_empty())
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "glob_braces_tests.rs"]
mod tests;
