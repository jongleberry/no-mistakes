//! Jest reads `@jest-environment` and `@jest-environment-options` pragmas from
//! the first block comment of a test file, and only when nothing but whitespace
//! comes before it. Extraction follows `jest-docblock` (`extract` + `parse`)
//! against a source the shared pass already holds, never a second read:
//! line comments and later block comments are not read, a pragma must start
//! its comment line, a continued value joins the following lines, and repeated
//! pragmas are invalid, as Jest rejects them.
//!
//! No maintained Rust crate parses `jest-docblock`'s pragma grammar (`oxc`
//! exposes raw comments only, and crates.io has only an experimental `0.0.2`
//! `docblock` crate that does not implement Jest's leading-comment,
//! continuation, duplicate-rejection, and line-tracking rules), so this module
//! scans the leading comment directly.

/// The raw docblock settings of one test file, with 1-based pragma lines.
#[derive(Debug, Clone, Default)]
pub struct JestDocblock {
    pub environment: Option<(String, u32)>,
    pub environment_options: Option<(String, u32)>,
    /// Jest throws when a pragma repeats, so the test cannot run under any
    /// statically known environment.
    pub environment_repeated: bool,
    pub environment_options_repeated: bool,
}

impl JestDocblock {
    pub fn is_empty(&self) -> bool {
        self.environment.is_none()
            && self.environment_options.is_none()
            && !self.environment_repeated
            && !self.environment_options_repeated
    }
}

/// Extract the first block comment as `jest-docblock`'s `extract` does: the
/// expression `^\s*\/\*\*?(?:.|\r?\n)*?\*\/` matches nothing after a shebang,
/// a line comment, or any code token.
pub fn extract(source: &str) -> Option<JestDocblock> {
    let rest = source.trim_start();
    let rest = rest.strip_prefix("/*")?;
    let rest = rest.strip_prefix('*').unwrap_or(rest);
    let end = rest.find("*/")?;
    let body = &rest[..end];
    let body_start = source.len() - rest.len();
    let base_line = 1 + source[..body_start].bytes().filter(|b| *b == b'\n').count() as u32;
    parse_body(body, base_line)
}

fn parse_body(body: &str, base_line: u32) -> Option<JestDocblock> {
    // `multilineRe` consumes the newline after both lines it joins, so a line
    // running into `*/` never continues or gains a continuation.
    let count = body.split('\n').count();
    let lines: Vec<(String, u32, bool)> = body
        .split('\n')
        .enumerate()
        .map(|(offset, raw)| {
            let raw = raw.strip_suffix('\r').unwrap_or(raw);
            let terminated = offset + 1 < count;
            (
                star_strip(raw).to_owned(),
                base_line + offset as u32,
                terminated,
            )
        })
        .collect();
    let joined = join_continuations(lines);
    let mut docblock = JestDocblock::default();
    for (text, number) in &joined {
        scan_line(text, *number, &mut docblock);
    }
    (!docblock.is_empty()).then_some(docblock)
}

/// `jest-docblock`'s `stringStartRe`: at each line start, drop leading spaces,
/// one `*`, and one space after it.
fn star_strip(text: &str) -> &str {
    let stripped = text.trim_start_matches(' ');
    match stripped.strip_prefix('*') {
        Some(after) => after.strip_prefix(' ').unwrap_or(after),
        None => text,
    }
}

/// `jest-docblock`'s `multilineRe`: a line whose first non-space character is
/// neither whitespace nor `@` and which holds neither `@` nor `//` continues
/// the pragma line above it, joined with one space.
fn join_continuations(lines: Vec<(String, u32, bool)>) -> Vec<(String, u32)> {
    let mut out: Vec<(String, u32, bool)> = Vec::new();
    for (text, number, terminated) in lines {
        let continues = terminated
            && out
                .last()
                .is_some_and(|(last, _, last_terminated)| *last_terminated && is_pragma_line(last))
            && is_continuation(&text);
        if continues {
            let last = out.last_mut().expect("continues implies a line");
            let continuation = text.trim_end().trim_start_matches(' ');
            last.0 = format!("{} {}", last.0.trim_end(), continuation);
        } else {
            out.push((text, number, terminated));
        }
    }
    out.into_iter()
        .map(|(text, number, _)| (text, number))
        .collect()
}

fn is_pragma_line(text: &str) -> bool {
    text.trim_start_matches(' ').starts_with('@')
}

fn is_continuation(text: &str) -> bool {
    let content = text.trim_start_matches(' ');
    let Some(first) = content.chars().next() else {
        return false;
    };
    if first.is_whitespace() || first == '@' {
        return false;
    }
    !content.contains('@') && !content.contains("//")
}

fn scan_line(text: &str, number: u32, docblock: &mut JestDocblock) {
    let text = text.trim_start_matches(' ');
    let Some(rest) = text.strip_prefix('@') else {
        return;
    };
    let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
    let name = &rest[..end];
    let value = strip_line_comment(rest[end..].trim_start_matches(' ')).trim();
    match name {
        "jest-environment" => {
            if docblock.environment.is_some() {
                docblock.environment_repeated = true;
            } else {
                docblock.environment = Some((value.to_owned(), number));
            }
        }
        "jest-environment-options" => {
            if docblock.environment_options.is_some() {
                docblock.environment_options_repeated = true;
            } else {
                docblock.environment_options = Some((value.to_owned(), number));
            }
        }
        _ => {}
    }
}

/// `jest-docblock`'s `lineCommentRe`: a `//` at the value's start or after
/// whitespace begins a comment that is not part of the pragma value.
fn strip_line_comment(value: &str) -> &str {
    let bytes = value.as_bytes();
    let mut index = 0;
    while index + 1 < bytes.len() {
        if bytes[index] == b'/'
            && bytes[index + 1] == b'/'
            && (index == 0
                || value[..index]
                    .chars()
                    .next_back()
                    .is_some_and(char::is_whitespace))
        {
            return &value[..index];
        }
        index += 1;
    }
    value
}

#[cfg(test)]
mod tests;
