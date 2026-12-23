use super::{matching_disable_directive, named_rule, DisableDirective, DISABLE_LINE};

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
        let text = source.lines().nth(line.checked_sub(1)? as usize)?;
        names_rule(text, rule).then_some(DisableDirective::Line { line })
    })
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
