use super::{matching_disable_directive, named_rule, DisableDirective};
use super::{DISABLE_LINE, DISABLE_NEXT_LINE};

const COMMENT_STARTS: [&str; 5] = ["//", "#", "--", "/*", "<!--"];

/// The directive written for `line`, whether or not it is in a real comment.
///
/// For a rule that chooses which line of a statement its finding goes on. It has only
/// text here, so an apostrophe earlier in the file must not hide the directive. The
/// shared filter knows the language and still decides whether the finding is suppressed.
pub fn written_disable_directive(
    source: &str,
    line: Option<u32>,
    rule: &str,
) -> Option<DisableDirective> {
    matching_disable_directive(source, line, rule).or_else(|| {
        let line = line?;
        let text = |line: u32| source.lines().nth(line.checked_sub(1)? as usize);
        let above = line.checked_sub(1)?;
        if text(above).is_some_and(|text| block_names_rule(text, rule)) {
            return Some(DisableDirective::NextLine { line: above });
        }
        names_rule(text(line)?, rule).then_some(DisableDirective::Line { line })
    })
}

/// Whether a one-line block comment has its line to itself, given the trimmed text
/// around it. `{` and `}` are the braces that a JSX comment needs.
#[doc(hidden)]
pub fn block_is_alone(before: &str, after: &str) -> bool {
    matches!((before, after), ("" | "{", "") | ("{", "}"))
}

/// A `/* ... */` or `{/* ... */}` that is alone on its line.
fn block_names_rule(text: &str, rule: &str) -> bool {
    let text = text.trim_start_matches('\u{FEFF}').trim();
    let (before, text) = match text.strip_prefix('{') {
        Some(text) => ("{", text.trim_start()),
        None => ("", text),
    };
    text.strip_prefix("/*")
        .and_then(|text| text.split_once("*/"))
        .filter(|(_, after)| block_is_alone(before, after.trim_start()))
        .and_then(|(body, _)| body.trim().strip_prefix(DISABLE_NEXT_LINE))
        .is_some_and(|part| named_rule(part.trim_start()) == rule)
}

fn names_rule(text: &str, rule: &str) -> bool {
    text.match_indices(DISABLE_LINE).any(|(at, _)| {
        let before = text[..at].trim_end();
        let after = &text[at + DISABLE_LINE.len()..];
        COMMENT_STARTS.iter().any(|start| before.ends_with(start))
            && named_rule(after.trim_start()) == rule
    })
}

#[cfg(test)]
#[path = "written_tests.rs"]
mod tests;
