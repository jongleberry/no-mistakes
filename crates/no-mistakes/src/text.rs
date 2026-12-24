pub const LEGACY_WORKFLOW_COMMAND_PREFIX: &str = "##[";
pub const AZURE_WORKFLOW_COMMAND_PREFIX: &str = "##vso[";

pub fn starts_with_workflow_command_prefix(value: &str) -> bool {
    value.starts_with(LEGACY_WORKFLOW_COMMAND_PREFIX)
        || value.starts_with(AZURE_WORKFLOW_COMMAND_PREFIX)
}

pub fn contains_workflow_command_prefix(value: &str) -> bool {
    value.contains(LEGACY_WORKFLOW_COMMAND_PREFIX) || value.contains(AZURE_WORKFLOW_COMMAND_PREFIX)
}

pub fn should_escape(character: char) -> bool {
    character.is_control()
        || matches!(character, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

pub(crate) fn escape_control_chars(value: &str) -> String {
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

#[doc(hidden)]
pub fn escape_workflow_log_line(line: &str, escaped: &mut String) {
    let trimmed = line.trim_start();
    let command = trimmed
        .starts_with("::")
        .then_some(line.len() - trimmed.len());
    for (index, character) in line.char_indices() {
        if command == Some(index) {
            escaped.push_str(r"\u{3a}");
        } else if starts_with_workflow_command_prefix(&line[index..]) {
            escaped.push_str(r"\u{23}");
        } else if should_escape(character) {
            escaped.extend(character.escape_default());
        } else {
            escaped.push(character);
        }
    }
}

pub(crate) fn js_line_breaks(source: &str) -> impl Iterator<Item = (usize, usize)> + '_ {
    source
        .match_indices(['\n', '\r', '\u{2028}', '\u{2029}'])
        .filter_map(move |(start, terminator)| {
            let end = start + terminator.len();
            match terminator {
                "\r" if source.as_bytes().get(end) == Some(&b'\n') => None,
                "\n" if start > 0 && source.as_bytes()[start - 1] == b'\r' => {
                    Some((start - 1, end))
                }
                _ => Some((start, end)),
            }
        })
}

/// Ends every JavaScript line with `\n` and keeps the length, so byte offsets stay valid.
pub(crate) fn normalize_js_line_breaks(source: &str) -> std::borrow::Cow<'_, str> {
    // str::lines and the header scanner already accept CRLF.
    if !source
        .match_indices(['\r', '\u{2028}', '\u{2029}'])
        .any(|(at, ch)| ch != "\r" || source.as_bytes().get(at + 1) != Some(&b'\n'))
    {
        return std::borrow::Cow::Borrowed(source);
    }
    let mut normalized = String::with_capacity(source.len());
    let mut previous_end = 0;
    for (start, end) in js_line_breaks(source) {
        normalized.push_str(&source[previous_end..start]);
        normalized.extend(std::iter::repeat_n(' ', end - start - 1));
        normalized.push('\n');
        previous_end = end;
    }
    normalized.push_str(&source[previous_end..]);
    std::borrow::Cow::Owned(normalized)
}

#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;
