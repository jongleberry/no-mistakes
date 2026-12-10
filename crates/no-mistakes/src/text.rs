pub fn should_escape(character: char) -> bool {
    character.is_control() || matches!(character, '\u{2028}' | '\u{2029}')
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
        } else if line[index..].starts_with("##[") {
            escaped.push_str(r"\u{23}");
        } else if should_escape(character) {
            escaped.extend(character.escape_default());
        } else {
            escaped.push(character);
        }
    }
}

#[cfg(test)]
#[path = "text_tests.rs"]
mod tests;
